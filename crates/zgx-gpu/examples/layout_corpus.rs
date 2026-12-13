//! A corpus of small layout cases, each written once as HTML: zgx lays every
//! case out (with the renderer's text) and writes where each box with an id
//! lies, and the same cases go into one page for Chrome to lay out.
//! `scripts/layout_corpus.py` measures that page in headless Chrome and lists
//! every box more than 0.01 px from where zgx put it.
//!
//!     cargo run -p zgx-gpu --example layout_corpus -- <out dir> [name prefix]
//!     python3 scripts/layout_corpus.py --chrome <chrome-headless-shell> <out dir>
//!
//! A case is a fragment of `<div id=… style=…>` elements: a container states
//! its `display` (flex or grid), and an element holding only text is a text.
//! `overflow: auto` (or `scroll`) makes a scroll viewport (`scroll`, or
//! `scroll_x` for a row), its scrollbar hidden in Chrome as zgx's overlays
//! take no room, and `[img:16]` in a text is a 16 px square image inline.
use std::sync::Arc;
use std::{collections::BTreeMap, fmt::Write as _};
use zgx::{
    compose::prelude::*,
    compose::{SpanIcon, TextSpan},
    layout::{ContentAlign, Length},
    scene::Align,
    widgets::Ui,
};

const W: f32 = 600.;
const H: f32 = 400.;

/// One element of a case.
struct El {
    id: Option<String>,
    style: Vec<(String, String)>,
    text: Option<String>,
    kids: Vec<El>,
}

/// A tiny parser for the corpus's own HTML: `<div …>` elements with `id` and
/// `style`, and text.
fn parse(src: &str) -> Vec<El> {
    let mut at = 0;
    let kids = elements(src.as_bytes(), &mut at);
    assert!(at >= src.len(), "unparsed at {at}: {src}");
    kids
}
fn elements(s: &[u8], at: &mut usize) -> Vec<El> {
    let mut out = Vec::new();
    loop {
        while *at < s.len() && s[*at].is_ascii_whitespace() {
            *at += 1;
        }
        if *at >= s.len() || s[*at..].starts_with(b"</") {
            return out;
        }
        assert_eq!(s[*at], b'<', "expected an element at {at}");
        let end = *at + s[*at..].iter().position(|&c| c == b'>').unwrap();
        let tag = std::str::from_utf8(&s[*at + 1..end]).unwrap();
        *at = end + 1;
        let attr = |name: &str| {
            let key = format!("{name}=\"");
            tag.find(&key).map(|i| {
                let rest = &tag[i + key.len()..];
                rest[..rest.find('"').unwrap()].to_string()
            })
        };
        let style = attr("style")
            .unwrap_or_default()
            .split(';')
            .filter_map(|d| {
                let (k, v) = d.split_once(':')?;
                Some((k.trim().to_string(), v.trim().to_string()))
            })
            .collect();
        // Text up to the next tag, or elements.
        let text_end = *at + s[*at..].iter().position(|&c| c == b'<').unwrap();
        let text = std::str::from_utf8(&s[*at..text_end]).unwrap().trim();
        let (text, kids) = if !text.is_empty() {
            *at = text_end;
            (Some(text.to_string()), Vec::new())
        } else {
            (None, elements(s, at))
        };
        assert!(s[*at..].starts_with(b"</div>"), "unclosed at {at}");
        *at += 6;
        out.push(El {
            id: attr("id"),
            style,
            text,
            kids,
        });
    }
}

fn px(v: &str) -> Option<f32> {
    v.strip_suffix("px").unwrap_or(v).parse().ok()
}
fn pct(v: &str) -> Option<f32> {
    v.strip_suffix('%')?.parse().ok()
}
fn len(v: &str) -> Length {
    if v == "auto" {
        Length::Auto
    } else if let Some(p) = pct(v) {
        Length::Percent(p / 100.)
    } else {
        Length::Px(px(v).unwrap_or_else(|| panic!("a length: {v}")))
    }
}
fn align(v: &str) -> Align {
    match v {
        "flex-start" | "start" | "self-start" => Align::Start,
        "flex-end" | "end" | "self-end" => Align::End,
        "center" => Align::Center,
        "baseline" => Align::Baseline,
        "stretch" | "normal" => Align::Stretch,
        _ => panic!("align: {v}"),
    }
}

fn view(el: &El, ui: &Ui) -> View {
    let get = |k: &str| {
        el.style
            .iter()
            .find(|(n, _)| n == k)
            .map(|(_, v)| v.as_str())
    };
    let scrolls = matches!(
        get("overflow").or(get("overflow-y")),
        Some("auto" | "scroll")
    );
    let mut v = if let Some(text_value) = &el.text {
        match text_value.contains("[img:") {
            true => inline_images(text_value),
            false => text(text_value.as_str()),
        }
    } else {
        match (get("display"), get("flex-direction")) {
            _ if scrolls && get("display") == Some("flex") && get("flex-direction").is_none() => {
                scroll_x(ui.signal(0.))
            }
            _ if scrolls => scroll(ui.signal(0.)),
            (Some("grid"), _) => div().grid(),
            (Some("flex"), Some("column" | "column-reverse")) => column(),
            (Some("flex"), _) => row(),
            _ => div(),
        }
    };
    for (k, val) in &el.style {
        let val = val.as_str();
        v = match k.as_str() {
            "display" => v,
            "flex-direction" => match val {
                "row-reverse" => v.flex_row_reverse(),
                "column-reverse" => v.flex_col_reverse(),
                _ => v,
            },
            "flex-wrap" => match val {
                "wrap" => v.flex_wrap(),
                "wrap-reverse" => v.flex_wrap_reverse(),
                _ => v.flex_nowrap(),
            },
            "width" | "height" | "min-width" | "max-width" | "min-height" | "max-height" => {
                size(v, k, val)
            }
            "margin" | "margin-left" | "margin-right" | "margin-top" | "margin-bottom" => {
                margin(v, k, val)
            }
            "padding" => {
                let n: Vec<f32> = val.split_whitespace().map(|x| px(x).unwrap()).collect();
                let (t, r, b, l) = match n[..] {
                    [a] => (a, a, a, a),
                    [y, x] => (y, x, y, x),
                    [t, x, b] => (t, x, b, x),
                    [t, r, b, l] => (t, r, b, l),
                    _ => panic!("padding: {val}"),
                };
                v.pt(t).pr(r).pb(b).pl(l)
            }
            "padding-left" => v.pl(px(val).unwrap()),
            "padding-right" => v.pr(px(val).unwrap()),
            "padding-top" => v.pt(px(val).unwrap()),
            "padding-bottom" => v.pb(px(val).unwrap()),
            "border-width" => v.border(px(val).unwrap()),
            "gap" => match len(val) {
                Length::Px(p) => v.gap(p),
                l => v.gap_x(l).gap_y(l),
            },
            "row-gap" => v.gap_y(len(val)),
            "column-gap" => v.gap_x(len(val)),
            "flex-grow" => v.flex_grow(val.parse().unwrap()),
            "flex-shrink" => v.flex_shrink(val.parse().unwrap()),
            "flex-basis" => v.flex_basis(len(val)),
            "align-items" => match align(val) {
                Align::Start => v.items_start(),
                Align::End => v.items_end(),
                Align::Center => v.items_center(),
                Align::Baseline => v.items_baseline(),
                Align::Stretch => v.items_stretch(),
            },
            "align-self" => v.align_self(align(val)),
            "align-content" => v.align_content(match val {
                "flex-start" | "start" => ContentAlign::Start,
                "flex-end" | "end" => ContentAlign::End,
                "center" => ContentAlign::Center,
                "stretch" | "normal" => ContentAlign::Stretch,
                "space-between" => ContentAlign::SpaceBetween,
                "space-around" => ContentAlign::SpaceAround,
                "space-evenly" => ContentAlign::SpaceEvenly,
                _ => panic!("align-content: {val}"),
            }),
            "justify-content" => match val {
                "flex-start" | "start" | "normal" => v.justify_start(),
                "flex-end" | "end" => v.justify_end(),
                "center" => v.justify_center(),
                "space-between" => v.justify_between(),
                "space-around" => v.justify_around(),
                "space-evenly" => v.justify_evenly(),
                "stretch" => v.justify_stretch(),
                _ => panic!("justify-content: {val}"),
            },
            "position" => match val {
                "absolute" => v.absolute(),
                "relative" => v.relative(),
                _ => panic!("position: {val}"),
            },
            "top" => v.top(len(val)),
            "left" => v.left(len(val)),
            "right" => v.right(len(val)),
            "bottom" => v.bottom(len(val)),
            "aspect-ratio" => v.aspect_ratio(match val.split_once('/') {
                Some((a, b)) => a.trim().parse::<f32>().unwrap() / b.trim().parse::<f32>().unwrap(),
                None => val.parse().unwrap(),
            }),
            "grid-template-columns" => v.grid_template_columns(val.parse().unwrap()),
            "grid-template-rows" => v.grid_template_rows(val.parse().unwrap()),
            "grid-column" => v.grid_column(val.parse().unwrap()),
            "grid-row" => v.grid_row(val.parse().unwrap()),
            "grid-auto-flow" => v.grid_flow(val.parse().unwrap()),
            "overflow" | "overflow-y" => match val {
                "hidden" => v.overflow_hidden(),
                _ => v,
            },
            "font-size" => v.text_size(px(val).unwrap()),
            "line-height" => v.line_height(px(val).unwrap()),
            "white-space" => v.text_wrap(val != "nowrap"),
            // Paint only.
            "background" | "border-style" | "border-color" => v,
            _ => panic!("unmapped: {k}: {val}"),
        };
    }
    if let Some(id) = &el.id {
        v = v.id(id.as_str());
    }
    v.children(el.kids.iter().map(|kid| view(kid, ui)))
}
/// A text with `[img:N]` squares in it: a paragraph whose images are
/// spans' leading icons, as wide and tall as CSS's `<img>`.
fn inline_images(src: &str) -> View {
    let svg = Arc::new(
        zgx::svg::SvgData::new(
            &br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="16" height="16"/></svg>"#[..],
        )
        .unwrap(),
    );
    let mut spans = Vec::new();
    let mut icon: Option<f32> = None;
    for (i, part) in src.split("[img:").enumerate() {
        let (size, rest) = match i {
            0 => (None, part),
            _ => {
                let (n, rest) = part.split_once(']').unwrap();
                (Some(n.parse::<f32>().unwrap()), rest)
            }
        };
        if let Some(size) = size
            && let Some(before) = icon.replace(size)
        {
            spans.push(image_span("", &svg, before));
        }
        if rest.is_empty() {
            continue;
        }
        spans.push(match icon.take() {
            Some(size) => image_span(rest, &svg, size),
            None => text_span(rest),
        });
    }
    if let Some(size) = icon {
        spans.push(image_span("", &svg, size));
    }
    rich_text().children(spans).into()
}
fn image_span(text: &str, svg: &Arc<zgx::svg::SvgData>, size: f32) -> TextSpan {
    text_span(text.to_string()).icon(SpanIcon {
        svg: svg.clone(),
        size,
        gap: 0.,
        tint: None,
        bg: None,
        radius: 0.,
        pad: 0.,
    })
}
fn size(v: View, k: &str, val: &str) -> View {
    if val == "auto" || val == "none" {
        return v;
    }
    if matches!(val, "min-content" | "max-content" | "fit-content") {
        let calc: zgx::size_calc::SizeCalc = val.parse().unwrap();
        return match k {
            "width" => v.w_calc(calc),
            "height" => v.h_calc(calc),
            "min-width" => v.min_w_calc(calc),
            "max-width" => v.max_w_calc(calc),
            "min-height" => v.min_h_calc(calc),
            _ => v.max_h_calc(calc),
        };
    }
    match (k, pct(val)) {
        ("width", Some(p)) => v.w_percent(p),
        ("height", Some(p)) => v.h_percent(p),
        ("min-width", Some(p)) => v.min_w_percent(p),
        ("max-width", Some(p)) => v.max_w_percent(p),
        ("min-height", Some(p)) => v.min_h_percent(p),
        ("max-height", Some(p)) => v.max_h_percent(p),
        ("width", None) => v.w(px(val).unwrap()),
        ("height", None) => v.h(px(val).unwrap()),
        ("min-width", None) => v.min_w(px(val).unwrap()),
        ("max-width", None) => v.max_w(px(val).unwrap()),
        ("min-height", None) => v.min_h(px(val).unwrap()),
        _ => v.max_h(px(val).unwrap()),
    }
}
fn margin(v: View, k: &str, val: &str) -> View {
    if k == "margin" && val.contains(' ') {
        let n: Vec<&str> = val.split_whitespace().collect();
        let (t, r, b, l) = match n[..] {
            [y, x] => (y, x, y, x),
            [t, x, b] => (t, x, b, x),
            [t, r, b, l] => (t, r, b, l),
            _ => panic!("margin: {val}"),
        };
        let v = margin(v, "margin-top", t);
        let v = margin(v, "margin-right", r);
        let v = margin(v, "margin-bottom", b);
        return margin(v, "margin-left", l);
    }
    let auto = val == "auto";
    let p = pct(val);
    let n = px(val);
    match (k, auto, p) {
        ("margin", true, _) => v.m_auto(),
        ("margin", _, Some(p)) => v.m_percent(p),
        ("margin", ..) => v.m(n.unwrap()),
        ("margin-left", true, _) => v.ml_auto(),
        ("margin-left", _, Some(p)) => v.ml_percent(p),
        ("margin-left", ..) => v.ml(n.unwrap()),
        ("margin-right", true, _) => v.mr_auto(),
        ("margin-right", _, Some(p)) => v.mr_percent(p),
        ("margin-right", ..) => v.mr(n.unwrap()),
        ("margin-top", true, _) => v.mt_auto(),
        ("margin-top", _, Some(p)) => v.mt_percent(p),
        ("margin-top", ..) => v.mt(n.unwrap()),
        (_, true, _) => v.mb_auto(),
        (_, _, Some(p)) => v.mb_percent(p),
        _ => v.mb(n.unwrap()),
    }
}

/// The element as the page writes it: text unwrapped unless it says, as
/// zgx's, and borders solid.
fn html(el: &El, out: &mut String) {
    let mut style = String::new();
    for (k, v) in &el.style {
        match k.as_str() {
            "border-width" => {
                let _ = write!(style, "border:{v} solid #000;");
            }
            _ => {
                let _ = write!(style, "{k}:{v};");
            }
        }
    }
    if el
        .style
        .iter()
        .any(|(k, v)| (k == "overflow" || k == "overflow-y") && (v == "auto" || v == "scroll"))
    {
        style.push_str("scrollbar-width:none;");
    }
    if el.text.is_some() && !el.style.iter().any(|(k, _)| k == "white-space") {
        style.push_str("white-space:nowrap;");
    }
    out.push_str("<div");
    if let Some(id) = &el.id {
        let _ = write!(out, " id=\"{id}\"");
    }
    let _ = write!(out, " style=\"{style}\">");
    if let Some(t) = &el.text {
        // `[img:N]`: an N px square image, inline.
        let mut rest = t.as_str();
        while let Some(at) = rest.find("[img:") {
            out.push_str(&rest[..at]);
            let (n, after) = rest[at + 5..].split_once(']').unwrap();
            let _ = write!(
                out,
                "<img style=\"width:{n}px;height:{n}px\" src=\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='{n}' height='{n}'/%3E\">"
            );
            rest = after;
        }
        out.push_str(rest);
    }
    for k in &el.kids {
        html(k, out);
    }
    out.push_str("</div>");
}
fn ids(el: &El, out: &mut Vec<String>) {
    if let Some(id) = &el.id {
        out.push(id.clone());
    }
    for k in &el.kids {
        ids(k, out);
    }
}

fn main() {
    let out = std::env::args().nth(1).expect("an output directory");
    std::fs::create_dir_all(&out).unwrap();
    let only = std::env::args().nth(2);
    let mut page = String::from(
        "<!doctype html><html><head><meta charset=utf-8><style>\
         *{box-sizing:border-box;margin:0;padding:0}\
         body{font-family:system-ui;font-size:16px;line-height:20px}\
         .case{display:flex;flex-direction:column;align-items:flex-start;\
         position:relative;width:600px;height:400px;overflow:hidden}\
         </style></head><body>",
    );
    let mut zgx = BTreeMap::new();
    let services = zgx_gpu::TextServices::new();
    for (name, src) in CASES {
        if only.as_deref().is_some_and(|o| !name.starts_with(o)) {
            continue;
        }
        let els = parse(src);
        let _ = write!(page, "<div class=case data-case=\"{name}\">");
        for el in &els {
            html(el, &mut page);
        }
        page.push_str("</div>");
        let mut ui = Ui::new(W, H);
        services.install(&mut ui.scene.borrow_mut());
        let kids: Vec<View> = els.iter().map(|el| view(el, &ui)).collect();
        let handle = ui.mount(
            column()
                .w(W)
                .h(H)
                .items_start()
                .relative()
                .text_size(16.)
                .line_height(20.)
                .children(kids),
        );
        ui.prepare_frame();
        let scene = ui.scene.borrow();
        let mut all = Vec::new();
        for el in &els {
            ids(el, &mut all);
        }
        let boxes: BTreeMap<String, [f32; 4]> = all
            .into_iter()
            .map(|id| {
                let r = scene.layout_bounds(handle.find(&id).unwrap());
                (id, [r.x, r.y, r.width, r.height])
            })
            .collect();
        zgx.insert(name.to_string(), boxes);
    }
    page.push_str(
        "<pre id=out></pre><script>\
         const all={};for(const c of document.querySelectorAll('.case')){\
         const o=c.getBoundingClientRect();const b={};\
         for(const e of c.querySelectorAll('[id]')){const r=e.getBoundingClientRect();\
         b[e.id]=[r.x-o.x,r.y-o.y,r.width,r.height];}all[c.dataset.case]=b;}\
         document.getElementById('out').textContent=JSON.stringify(all);</script></body></html>",
    );
    std::fs::write(format!("{out}/corpus.html"), page).unwrap();
    let mut json = String::from("{");
    for (i, (name, boxes)) in zgx.iter().enumerate() {
        if i > 0 {
            json.push(',');
        }
        let _ = write!(json, "\"{name}\":{{");
        for (j, (id, b)) in boxes.iter().enumerate() {
            if j > 0 {
                json.push(',');
            }
            let _ = write!(json, "\"{id}\":[{},{},{},{}]", b[0], b[1], b[2], b[3]);
        }
        json.push('}');
    }
    json.push('}');
    std::fs::write(format!("{out}/zgx.json"), json).unwrap();
    println!("{} cases", zgx.len());
}

/// Leaf boxes are `display:block` divs with sizes; a container says flex
/// or grid.
const CASES: &[(&str, &str)] = &[
    // ---- flex: grow, shrink, basis
    (
        "flex_grow_equal",
        r#"<div id="r" style="display:flex;width:300px;height:40px"><div id="a" style="flex-grow:1"></div><div id="b" style="flex-grow:1"></div></div>"#,
    ),
    (
        "flex_grow_ratio",
        r#"<div id="r" style="display:flex;width:300px;height:40px"><div id="a" style="flex-grow:1;width:20px"></div><div id="b" style="flex-grow:2;width:40px"></div><div id="c" style="width:50px"></div></div>"#,
    ),
    (
        "flex_grow_fraction",
        r#"<div id="r" style="display:flex;width:300px;height:40px"><div id="a" style="flex-grow:0.2;width:20px"></div><div id="b" style="flex-grow:0.3;width:20px"></div></div>"#,
    ),
    (
        "flex_grow_max",
        r#"<div id="r" style="display:flex;width:300px;height:40px"><div id="a" style="flex-grow:1;max-width:50px"></div><div id="b" style="flex-grow:1"></div></div>"#,
    ),
    (
        "flex_grow_min",
        r#"<div id="r" style="display:flex;width:300px;height:40px"><div id="a" style="flex-grow:1;min-width:200px"></div><div id="b" style="flex-grow:1"></div></div>"#,
    ),
    (
        "flex_grow_fraction_one",
        r#"<div id="r" style="display:flex;width:300px;height:40px"><div id="a" style="flex-grow:0.5;width:20px"></div></div>"#,
    ),
    (
        "flex_grow_fraction_max",
        r#"<div id="r" style="display:flex;width:300px;height:40px"><div id="a" style="flex-grow:0.4;width:20px;max-width:60px"></div><div id="b" style="flex-grow:0.4;width:20px"></div></div>"#,
    ),
    (
        "flex_grow_min_two",
        r#"<div id="r" style="display:flex;width:300px;height:40px"><div id="a" style="flex-grow:1;min-width:120px"></div><div id="b" style="flex-grow:1;min-width:130px"></div><div id="c" style="flex-grow:2"></div></div>"#,
    ),
    (
        "flex_grow_min_and_max",
        r#"<div id="r" style="display:flex;width:300px;height:40px"><div id="a" style="flex-grow:1;max-width:40px"></div><div id="b" style="flex-grow:1;min-width:200px"></div><div id="c" style="flex-grow:1"></div></div>"#,
    ),
    (
        "flex_grow_width_min",
        r#"<div id="r" style="display:flex;width:300px;height:40px"><div id="a" style="flex-grow:1;width:50px;min-width:100px"></div><div id="b" style="flex-grow:1;width:50px"></div></div>"#,
    ),
    (
        "flex_grow_width_max",
        r#"<div id="r" style="display:flex;width:300px;height:40px"><div id="a" style="flex-grow:1;width:150px;max-width:100px"></div><div id="b" style="flex-grow:1;width:50px"></div></div>"#,
    ),
    (
        "flex_shrink_fraction",
        r#"<div id="r" style="display:flex;width:200px;height:40px"><div id="a" style="width:150px;flex-shrink:0.25"></div><div id="b" style="width:150px;flex-shrink:0.25"></div></div>"#,
    ),
    (
        "flex_shrink_width_max",
        r#"<div id="r" style="display:flex;width:200px;height:40px"><div id="a" style="width:300px;max-width:150px"></div><div id="b" style="width:150px"></div></div>"#,
    ),
    (
        "flex_shrink_min_two",
        r#"<div id="r" style="display:flex;width:200px;height:40px"><div id="a" style="width:150px;min-width:110px"></div><div id="b" style="width:150px;min-width:60px"></div><div id="c" style="width:100px"></div></div>"#,
    ),
    (
        "flex_col_grow_min",
        r#"<div id="r" style="display:flex;flex-direction:column;width:100px;height:300px"><div id="a" style="flex-grow:1;min-height:200px"></div><div id="b" style="flex-grow:1"></div></div>"#,
    ),
    (
        "flex_col_grow_fraction",
        r#"<div id="r" style="display:flex;flex-direction:column;width:100px;height:300px"><div id="a" style="flex-grow:0.25;height:20px"></div><div id="b" style="flex-grow:0.25"></div></div>"#,
    ),
    (
        "flex_shrink_equal",
        r#"<div id="r" style="display:flex;width:200px;height:40px"><div id="a" style="width:150px"></div><div id="b" style="width:150px"></div></div>"#,
    ),
    (
        "flex_shrink_weighted",
        r#"<div id="r" style="display:flex;width:200px;height:40px"><div id="a" style="width:100px;flex-shrink:1"></div><div id="b" style="width:200px;flex-shrink:3"></div></div>"#,
    ),
    (
        "flex_shrink_zero",
        r#"<div id="r" style="display:flex;width:200px;height:40px"><div id="a" style="width:150px;flex-shrink:0"></div><div id="b" style="width:150px"></div></div>"#,
    ),
    (
        "flex_shrink_min",
        r#"<div id="r" style="display:flex;width:200px;height:40px"><div id="a" style="width:150px;min-width:120px"></div><div id="b" style="width:150px"></div></div>"#,
    ),
    (
        "flex_shrink_overflow",
        r#"<div id="r" style="display:flex;width:100px;height:40px"><div id="a" style="width:150px;flex-shrink:0"></div><div id="b" style="width:50px;flex-shrink:0"></div></div>"#,
    ),
    (
        "flex_basis_px",
        r#"<div id="r" style="display:flex;width:300px;height:40px"><div id="a" style="flex-basis:50px;flex-grow:1"></div><div id="b" style="flex-basis:100px;flex-grow:1"></div></div>"#,
    ),
    (
        "flex_basis_pct",
        r#"<div id="r" style="display:flex;width:300px;height:40px"><div id="a" style="flex-basis:25%"></div><div id="b" style="flex-basis:50%"></div></div>"#,
    ),
    (
        "flex_basis_zero",
        r#"<div id="r" style="display:flex;width:300px;height:40px"><div id="a" style="flex-basis:0px;flex-grow:1;width:100px"></div><div id="b" style="flex-basis:0px;flex-grow:2"></div></div>"#,
    ),
    (
        "flex_basis_over_width",
        r#"<div id="r" style="display:flex;width:300px;height:40px"><div id="a" style="flex-basis:80px;width:200px"></div><div id="b" style="width:30px"></div></div>"#,
    ),
    (
        "flex_basis_shrink",
        r#"<div id="r" style="display:flex;width:200px;height:40px"><div id="a" style="flex-basis:150px"></div><div id="b" style="flex-basis:150px;flex-shrink:2"></div></div>"#,
    ),
    (
        "flex_basis_column",
        r#"<div id="r" style="display:flex;flex-direction:column;width:100px;height:300px"><div id="a" style="flex-basis:50px;flex-grow:1"></div><div id="b" style="flex-basis:100px"></div></div>"#,
    ),
    (
        "flex_col_grow",
        r#"<div id="r" style="display:flex;flex-direction:column;width:100px;height:300px"><div id="a" style="flex-grow:1"></div><div id="b" style="height:50px"></div><div id="c" style="flex-grow:2"></div></div>"#,
    ),
    (
        "flex_col_shrink",
        r#"<div id="r" style="display:flex;flex-direction:column;width:100px;height:100px"><div id="a" style="height:80px"></div><div id="b" style="height:80px"></div></div>"#,
    ),
    (
        "flex_padding_border",
        r#"<div id="r" style="display:flex;width:300px;height:60px;padding:10px;border-width:3px"><div id="a" style="flex-grow:1;padding:5px"></div><div id="b" style="width:50px;border-width:4px"></div></div>"#,
    ),
    (
        "flex_grow_padding_child",
        r#"<div id="r" style="display:flex;width:300px;height:40px"><div id="a" style="flex-grow:1;padding-left:40px"></div><div id="b" style="flex-grow:1"></div></div>"#,
    ),
    // ---- flex: align, justify
    (
        "justify_center",
        r#"<div id="r" style="display:flex;width:300px;height:40px;justify-content:center"><div id="a" style="width:50px"></div><div id="b" style="width:30px"></div></div>"#,
    ),
    (
        "justify_end",
        r#"<div id="r" style="display:flex;width:300px;height:40px;justify-content:flex-end"><div id="a" style="width:50px"></div><div id="b" style="width:30px"></div></div>"#,
    ),
    (
        "justify_between",
        r#"<div id="r" style="display:flex;width:300px;height:40px;justify-content:space-between"><div id="a" style="width:50px"></div><div id="b" style="width:30px"></div><div id="c" style="width:20px"></div></div>"#,
    ),
    (
        "justify_around",
        r#"<div id="r" style="display:flex;width:300px;height:40px;justify-content:space-around"><div id="a" style="width:50px"></div><div id="b" style="width:30px"></div><div id="c" style="width:20px"></div></div>"#,
    ),
    (
        "justify_evenly",
        r#"<div id="r" style="display:flex;width:300px;height:40px;justify-content:space-evenly"><div id="a" style="width:50px"></div><div id="b" style="width:30px"></div><div id="c" style="width:20px"></div></div>"#,
    ),
    (
        "justify_between_one",
        r#"<div id="r" style="display:flex;width:300px;height:40px;justify-content:space-between"><div id="a" style="width:50px"></div></div>"#,
    ),
    (
        "justify_around_one",
        r#"<div id="r" style="display:flex;width:300px;height:40px;justify-content:space-around"><div id="a" style="width:50px"></div></div>"#,
    ),
    (
        "justify_center_overflow",
        r#"<div id="r" style="display:flex;width:100px;height:40px;justify-content:center"><div id="a" style="width:150px;flex-shrink:0"></div></div>"#,
    ),
    (
        "justify_between_overflow",
        r#"<div id="r" style="display:flex;width:100px;height:40px;justify-content:space-between"><div id="a" style="width:80px;flex-shrink:0"></div><div id="b" style="width:80px;flex-shrink:0"></div></div>"#,
    ),
    (
        "justify_col_center",
        r#"<div id="r" style="display:flex;flex-direction:column;width:100px;height:200px;justify-content:center"><div id="a" style="height:50px"></div><div id="b" style="height:30px"></div></div>"#,
    ),
    (
        "align_items_center",
        r#"<div id="r" style="display:flex;width:300px;height:100px;align-items:center"><div id="a" style="width:50px;height:20px"></div><div id="b" style="width:50px;height:60px"></div></div>"#,
    ),
    (
        "align_items_end",
        r#"<div id="r" style="display:flex;width:300px;height:100px;align-items:flex-end"><div id="a" style="width:50px;height:20px"></div><div id="b" style="width:50px;height:60px"></div></div>"#,
    ),
    (
        "align_items_stretch",
        r#"<div id="r" style="display:flex;width:300px;height:100px"><div id="a" style="width:50px"></div><div id="b" style="width:50px;height:60px"></div><div id="c" style="width:50px;max-height:30px"></div></div>"#,
    ),
    (
        "align_items_stretch_auto_height",
        r#"<div id="r" style="display:flex;width:300px"><div id="a" style="width:50px"></div><div id="b" style="width:50px;height:60px"></div></div>"#,
    ),
    (
        "align_self_mix",
        r#"<div id="r" style="display:flex;width:300px;height:100px;align-items:flex-start"><div id="a" style="width:50px;height:20px;align-self:flex-end"></div><div id="b" style="width:50px;height:20px;align-self:center"></div><div id="c" style="width:50px;align-self:stretch"></div></div>"#,
    ),
    (
        "align_col_center",
        r#"<div id="r" style="display:flex;flex-direction:column;width:200px;height:100px;align-items:center"><div id="a" style="width:50px;height:20px"></div><div id="b" style="height:20px"></div></div>"#,
    ),
    (
        "align_col_stretch_max",
        r#"<div id="r" style="display:flex;flex-direction:column;width:200px;height:100px"><div id="a" style="max-width:80px;height:20px"></div><div id="b" style="min-width:250px;height:20px"></div></div>"#,
    ),
    (
        "align_center_overflow",
        r#"<div id="r" style="display:flex;width:300px;height:40px;align-items:center"><div id="a" style="width:50px;height:80px"></div></div>"#,
    ),
    // ---- flex: wrap
    (
        "wrap_basic",
        r#"<div id="r" style="display:flex;flex-wrap:wrap;width:200px"><div id="a" style="width:80px;height:20px"></div><div id="b" style="width:80px;height:30px"></div><div id="c" style="width:80px;height:20px"></div></div>"#,
    ),
    (
        "wrap_gap",
        r#"<div id="r" style="display:flex;flex-wrap:wrap;width:200px;gap:10px"><div id="a" style="width:90px;height:20px"></div><div id="b" style="width:90px;height:20px"></div><div id="c" style="width:90px;height:20px"></div></div>"#,
    ),
    (
        "wrap_row_col_gap",
        r#"<div id="r" style="display:flex;flex-wrap:wrap;width:200px;row-gap:12px;column-gap:4px"><div id="a" style="width:96px;height:20px"></div><div id="b" style="width:96px;height:20px"></div><div id="c" style="width:96px;height:20px"></div></div>"#,
    ),
    (
        "wrap_grow",
        r#"<div id="r" style="display:flex;flex-wrap:wrap;width:200px"><div id="a" style="width:80px;height:20px;flex-grow:1"></div><div id="b" style="width:80px;height:20px;flex-grow:1"></div><div id="c" style="width:80px;height:20px;flex-grow:1"></div></div>"#,
    ),
    (
        "wrap_height_stretch",
        r#"<div id="r" style="display:flex;flex-wrap:wrap;width:200px;height:100px"><div id="a" style="width:120px"></div><div id="b" style="width:120px"></div></div>"#,
    ),
    (
        "wrap_content_start",
        r#"<div id="r" style="display:flex;flex-wrap:wrap;width:200px;height:100px;align-content:flex-start"><div id="a" style="width:120px;height:20px"></div><div id="b" style="width:120px;height:20px"></div></div>"#,
    ),
    (
        "wrap_content_center",
        r#"<div id="r" style="display:flex;flex-wrap:wrap;width:200px;height:100px;align-content:center"><div id="a" style="width:120px;height:20px"></div><div id="b" style="width:120px;height:20px"></div></div>"#,
    ),
    (
        "wrap_content_between",
        r#"<div id="r" style="display:flex;flex-wrap:wrap;width:200px;height:100px;align-content:space-between"><div id="a" style="width:120px;height:20px"></div><div id="b" style="width:120px;height:20px"></div></div>"#,
    ),
    (
        "wrap_content_around",
        r#"<div id="r" style="display:flex;flex-wrap:wrap;width:200px;height:100px;align-content:space-around"><div id="a" style="width:120px;height:20px"></div><div id="b" style="width:120px;height:20px"></div></div>"#,
    ),
    (
        "wrap_content_evenly",
        r#"<div id="r" style="display:flex;flex-wrap:wrap;width:200px;height:100px;align-content:space-evenly"><div id="a" style="width:120px;height:20px"></div><div id="b" style="width:120px;height:20px"></div></div>"#,
    ),
    (
        "wrap_content_default",
        r#"<div id="r" style="display:flex;flex-wrap:wrap;width:200px;height:100px"><div id="a" style="width:120px;height:20px"></div><div id="b" style="width:120px;height:20px"></div></div>"#,
    ),
    (
        "wrap_reverse",
        r#"<div id="r" style="display:flex;flex-wrap:wrap-reverse;width:200px"><div id="a" style="width:120px;height:20px"></div><div id="b" style="width:120px;height:30px"></div></div>"#,
    ),
    (
        "wrap_column",
        r#"<div id="r" style="display:flex;flex-direction:column;flex-wrap:wrap;height:100px"><div id="a" style="width:40px;height:60px"></div><div id="b" style="width:50px;height:60px"></div><div id="c" style="width:30px;height:30px"></div></div>"#,
    ),
    (
        "wrap_shrink_to_fit",
        r#"<div id="r" style="display:flex;flex-wrap:wrap;max-width:200px"><div id="a" style="width:120px;height:20px"></div><div id="b" style="width:120px;height:20px"></div></div>"#,
    ),
    (
        "nowrap_overflow_shrink",
        r#"<div id="r" style="display:flex;width:200px"><div id="a" style="width:120px;height:20px"></div><div id="b" style="width:120px;height:20px"></div></div>"#,
    ),
    // ---- flex: gap, margins
    (
        "gap_row",
        r#"<div id="r" style="display:flex;width:300px;height:40px;gap:12px"><div id="a" style="flex-grow:1"></div><div id="b" style="flex-grow:1"></div><div id="c" style="flex-grow:1"></div></div>"#,
    ),
    (
        "gap_col",
        r#"<div id="r" style="display:flex;flex-direction:column;width:100px;height:300px;gap:12px"><div id="a" style="flex-grow:1"></div><div id="b" style="height:40px"></div></div>"#,
    ),
    (
        "gap_pct_row",
        r#"<div id="r" style="display:flex;width:300px;height:40px;column-gap:10%"><div id="a" style="flex-grow:1"></div><div id="b" style="flex-grow:1"></div></div>"#,
    ),
    (
        "margin_auto_left",
        r#"<div id="r" style="display:flex;width:300px;height:40px"><div id="a" style="width:50px"></div><div id="b" style="width:50px;margin-left:auto"></div></div>"#,
    ),
    (
        "margin_auto_both",
        r#"<div id="r" style="display:flex;width:300px;height:100px"><div id="a" style="width:50px;height:20px;margin:auto"></div></div>"#,
    ),
    (
        "margin_auto_two",
        r#"<div id="r" style="display:flex;width:300px;height:40px"><div id="a" style="width:50px;margin-left:auto"></div><div id="b" style="width:50px;margin-left:auto"></div></div>"#,
    ),
    (
        "margin_auto_vs_justify",
        r#"<div id="r" style="display:flex;width:300px;height:40px;justify-content:center"><div id="a" style="width:50px;margin-right:auto"></div><div id="b" style="width:50px"></div></div>"#,
    ),
    (
        "margin_auto_cross",
        r#"<div id="r" style="display:flex;width:300px;height:100px"><div id="a" style="width:50px;height:20px;margin-top:auto"></div><div id="b" style="width:50px;margin-bottom:auto;height:20px"></div></div>"#,
    ),
    (
        "margin_px_grow",
        r#"<div id="r" style="display:flex;width:300px;height:40px"><div id="a" style="flex-grow:1;margin-left:10px;margin-right:20px"></div><div id="b" style="flex-grow:1"></div></div>"#,
    ),
    (
        "margin_negative",
        r#"<div id="r" style="display:flex;width:300px;height:40px"><div id="a" style="width:50px"></div><div id="b" style="width:50px;margin-left:-20px"></div></div>"#,
    ),
    (
        "margin_pct",
        r#"<div id="r" style="display:flex;width:300px;height:100px"><div id="a" style="width:50px;height:20px;margin-left:10%;margin-top:5%"></div></div>"#,
    ),
    (
        "margin_stretch_cross",
        r#"<div id="r" style="display:flex;width:300px;height:100px"><div id="a" style="width:50px;margin-top:10px;margin-bottom:15px"></div></div>"#,
    ),
    // ---- flex: min/max, nesting, reverse
    (
        "min_max_clamp_grow",
        r#"<div id="r" style="display:flex;width:400px;height:40px"><div id="a" style="flex-grow:1;max-width:100px"></div><div id="b" style="flex-grow:1;max-width:120px"></div><div id="c" style="flex-grow:1"></div></div>"#,
    ),
    (
        "min_max_clamp_shrink",
        r#"<div id="r" style="display:flex;width:200px;height:40px"><div id="a" style="width:150px;min-width:130px"></div><div id="b" style="width:150px;min-width:20px"></div><div id="c" style="width:50px"></div></div>"#,
    ),
    (
        "max_height_col",
        r#"<div id="r" style="display:flex;flex-direction:column;width:100px;height:300px"><div id="a" style="flex-grow:1;max-height:50px"></div><div id="b" style="flex-grow:1"></div></div>"#,
    ),
    (
        "min_width_pct",
        r#"<div id="r" style="display:flex;width:300px;height:40px"><div id="a" style="width:10px;min-width:50%"></div><div id="b" style="flex-grow:1"></div></div>"#,
    ),
    (
        "max_width_pct",
        r#"<div id="r" style="display:flex;width:300px;height:40px"><div id="a" style="flex-grow:1;max-width:20%"></div><div id="b" style="flex-grow:1"></div></div>"#,
    ),
    (
        "nested_rows",
        r#"<div id="r" style="display:flex;width:300px;height:60px"><div id="a" style="display:flex;flex-grow:1;padding:5px"><div id="a1" style="flex-grow:1"></div><div id="a2" style="width:30px"></div></div><div id="b" style="width:80px"></div></div>"#,
    ),
    (
        "nested_col_in_row",
        r#"<div id="r" style="display:flex;width:300px"><div id="a" style="display:flex;flex-direction:column;flex-grow:1;gap:4px"><div id="a1" style="height:20px"></div><div id="a2" style="height:30px;width:50px"></div></div><div id="b" style="width:80px;height:10px"></div></div>"#,
    ),
    (
        "nested_shrink_wrap",
        r#"<div id="r" style="display:flex;align-items:flex-start"><div id="a" style="display:flex;padding:4px;gap:6px"><div id="a1" style="width:30px;height:20px"></div><div id="a2" style="width:40px;height:20px"></div></div></div>"#,
    ),
    (
        "nested_min_content",
        r#"<div id="r" style="display:flex;width:100px;height:40px"><div id="a" style="display:flex;flex-grow:1"><div id="a1" style="width:80px;flex-shrink:0"></div></div><div id="b" style="width:60px"></div></div>"#,
    ),
    (
        "nested_overflow_hidden",
        r#"<div id="r" style="display:flex;width:100px;height:40px"><div id="a" style="display:flex;flex-grow:1;overflow:hidden"><div id="a1" style="width:80px;flex-shrink:0"></div></div><div id="b" style="width:60px"></div></div>"#,
    ),
    (
        "row_reverse",
        r#"<div id="r" style="display:flex;flex-direction:row-reverse;width:300px;height:40px;gap:5px"><div id="a" style="width:50px"></div><div id="b" style="width:30px"></div></div>"#,
    ),
    (
        "col_reverse_justify",
        r#"<div id="r" style="display:flex;flex-direction:column-reverse;width:100px;height:200px;justify-content:flex-end"><div id="a" style="height:50px"></div><div id="b" style="height:30px"></div></div>"#,
    ),
    (
        "row_reverse_margin_auto",
        r#"<div id="r" style="display:flex;flex-direction:row-reverse;width:300px;height:40px"><div id="a" style="width:50px;margin-right:auto"></div><div id="b" style="width:30px"></div></div>"#,
    ),
    (
        "shrink_wrap_row",
        r#"<div id="r" style="display:flex;padding:3px"><div id="a" style="width:40px;height:20px"></div><div id="b" style="width:60px;height:10px"></div></div>"#,
    ),
    (
        "shrink_wrap_col_items_start",
        r#"<div id="r" style="display:flex;flex-direction:column;align-items:flex-start;padding:3px"><div id="a" style="width:40px;height:20px"></div><div id="b" style="width:60px;height:10px"></div></div>"#,
    ),
    (
        "percent_width_child",
        r#"<div id="r" style="display:flex;width:300px;height:40px"><div id="a" style="width:50%"></div><div id="b" style="width:25%"></div></div>"#,
    ),
    (
        "percent_height_child",
        r#"<div id="r" style="display:flex;width:300px;height:200px;align-items:flex-start"><div id="a" style="width:50px;height:50%"></div><div id="b" style="width:50px;height:25%;margin-top:10px"></div></div>"#,
    ),
    (
        "percent_in_padding_box",
        r#"<div id="r" style="display:flex;width:300px;height:100px;padding:20px;align-items:flex-start"><div id="a" style="width:50%;height:50%"></div></div>"#,
    ),
    (
        "percent_indefinite_height",
        r#"<div id="r" style="display:flex;width:300px;align-items:flex-start"><div id="a" style="width:50px;height:50%"></div><div id="b" style="width:50px;height:40px"></div></div>"#,
    ),
    (
        "percent_stretched_parent",
        r#"<div id="r" style="display:flex;width:300px;height:100px"><div id="a" style="display:flex;width:100px;align-items:flex-start"><div id="a1" style="width:50%;height:50%"></div></div></div>"#,
    ),
    // ---- aspect ratio
    (
        "aspect_width",
        r#"<div id="r" style="display:flex;width:300px;align-items:flex-start"><div id="a" style="width:100px;aspect-ratio:2"></div></div>"#,
    ),
    (
        "aspect_height",
        r#"<div id="r" style="display:flex;width:300px;align-items:flex-start"><div id="a" style="height:40px;aspect-ratio:16/9"></div></div>"#,
    ),
    (
        "aspect_stretch",
        r#"<div id="r" style="display:flex;flex-direction:column;width:200px"><div id="a" style="aspect-ratio:4"></div></div>"#,
    ),
    (
        "aspect_grow",
        r#"<div id="r" style="display:flex;width:300px;align-items:flex-start"><div id="a" style="flex-grow:1;aspect-ratio:3"></div><div id="b" style="width:60px;height:10px"></div></div>"#,
    ),
    (
        "aspect_max",
        r#"<div id="r" style="display:flex;width:300px;align-items:flex-start"><div id="a" style="width:200px;max-height:50px;aspect-ratio:1"></div></div>"#,
    ),
    (
        "aspect_min_width",
        r#"<div id="r" style="display:flex;width:300px;align-items:flex-start"><div id="a" style="height:20px;min-width:100px;aspect-ratio:1"></div></div>"#,
    ),
    // ---- absolute
    (
        "abs_insets",
        r#"<div id="r" style="display:flex;width:300px;height:200px;position:relative"><div id="a" style="position:absolute;left:10px;top:20px;width:50px;height:30px"></div></div>"#,
    ),
    (
        "abs_right_bottom",
        r#"<div id="r" style="display:flex;width:300px;height:200px;position:relative"><div id="a" style="position:absolute;right:10px;bottom:20px;width:50px;height:30px"></div></div>"#,
    ),
    (
        "abs_stretch",
        r#"<div id="r" style="display:flex;width:300px;height:200px;position:relative"><div id="a" style="position:absolute;left:10px;right:20px;top:5px;bottom:15px"></div></div>"#,
    ),
    (
        "abs_pct",
        r#"<div id="r" style="display:flex;width:300px;height:200px;position:relative"><div id="a" style="position:absolute;left:10%;top:25%;width:50%;height:10%"></div></div>"#,
    ),
    (
        "abs_padding",
        r#"<div id="r" style="display:flex;width:300px;height:200px;position:relative;padding:20px;border-width:5px"><div id="a" style="position:absolute;left:0px;top:0px;width:50px;height:30px"></div><div id="b" style="position:absolute;right:0px;bottom:0px;width:50px;height:30px"></div></div>"#,
    ),
    (
        "abs_static_center",
        r#"<div id="r" style="display:flex;width:300px;height:200px;position:relative;justify-content:center;align-items:center"><div id="a" style="position:absolute;width:50px;height:30px"></div></div>"#,
    ),
    (
        "abs_static_end",
        r#"<div id="r" style="display:flex;width:300px;height:200px;position:relative;justify-content:flex-end;align-items:flex-end"><div id="a" style="position:absolute;width:50px;height:30px"></div></div>"#,
    ),
    (
        "abs_static_padding",
        r#"<div id="r" style="display:flex;width:300px;height:200px;position:relative;padding:15px"><div id="a" style="position:absolute;width:50px;height:30px"></div></div>"#,
    ),
    (
        "abs_shrink_to_fit",
        r#"<div id="r" style="display:flex;width:300px;height:200px;position:relative"><div id="a" style="display:flex;position:absolute;left:10px;top:10px;padding:4px"><div id="a1" style="width:40px;height:20px"></div><div id="a2" style="width:30px;height:20px"></div></div></div>"#,
    ),
    (
        "abs_auto_margin",
        r#"<div id="r" style="display:flex;width:300px;height:200px;position:relative"><div id="a" style="position:absolute;left:0px;right:0px;width:100px;height:30px;margin-left:auto;margin-right:auto"></div></div>"#,
    ),
    (
        "abs_ancestor",
        r#"<div id="r" style="display:flex;width:300px;height:200px;position:relative;padding:10px"><div id="m" style="display:flex;width:100px;height:100px;margin-left:30px"><div id="a" style="position:absolute;right:0px;top:0px;width:20px;height:20px"></div></div></div>"#,
    ),
    (
        "abs_aspect",
        r#"<div id="r" style="display:flex;width:300px;height:200px;position:relative"><div id="a" style="position:absolute;left:0px;top:0px;width:80px;aspect-ratio:2"></div></div>"#,
    ),
    (
        "relative_offset",
        r#"<div id="r" style="display:flex;width:300px;height:100px"><div id="a" style="width:50px;height:20px;position:relative;left:10px;top:5px"></div><div id="b" style="width:50px;height:20px"></div></div>"#,
    ),
    // ---- grid
    (
        "grid_fixed",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:100px 50px;grid-template-rows:30px 40px"><div id="a"></div><div id="b"></div><div id="c"></div><div id="d"></div></div>"#,
    ),
    (
        "grid_fr",
        r#"<div id="r" style="display:grid;width:300px;height:100px;grid-template-columns:1fr 2fr;grid-template-rows:1fr 3fr"><div id="a"></div><div id="b"></div><div id="c"></div><div id="d"></div></div>"#,
    ),
    (
        "grid_fr_gap",
        r#"<div id="r" style="display:grid;width:300px;height:100px;grid-template-columns:1fr 1fr 1fr;gap:10px"><div id="a"></div><div id="b"></div><div id="c"></div><div id="d"></div></div>"#,
    ),
    (
        "grid_mixed",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:60px 1fr auto"><div id="a" style="height:20px"></div><div id="b" style="height:20px"></div><div id="c" style="width:40px;height:20px"></div></div>"#,
    ),
    (
        "grid_minmax",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:minmax(100px, 1fr) minmax(50px, 80px) 1fr"><div id="a" style="height:20px"></div><div id="b" style="height:20px"></div><div id="c" style="height:20px"></div></div>"#,
    ),
    (
        "grid_minmax_narrow",
        r#"<div id="r" style="display:grid;width:150px;grid-template-columns:minmax(100px, 1fr) minmax(100px, 1fr)"><div id="a" style="height:20px"></div><div id="b" style="height:20px"></div></div>"#,
    ),
    (
        "grid_auto_fill",
        r#"<div id="r" style="display:grid;width:330px;grid-template-columns:repeat(auto-fill, minmax(100px, 1fr));gap:10px"><div id="a" style="height:20px"></div><div id="b" style="height:20px"></div></div>"#,
    ),
    (
        "grid_auto_fit",
        r#"<div id="r" style="display:grid;width:330px;grid-template-columns:repeat(auto-fit, minmax(100px, 1fr));gap:10px"><div id="a" style="height:20px"></div><div id="b" style="height:20px"></div></div>"#,
    ),
    (
        "grid_repeat",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:repeat(3, 1fr)"><div id="a" style="height:20px"></div><div id="b" style="height:20px"></div><div id="c" style="height:20px"></div><div id="d" style="height:30px"></div></div>"#,
    ),
    (
        "grid_span",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:repeat(3, 1fr);grid-template-rows:20px 20px 20px"><div id="a" style="grid-column:1 / span 2"></div><div id="b" style="grid-row:1 / span 3"></div><div id="c"></div><div id="d"></div></div>"#,
    ),
    (
        "grid_placement",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:repeat(3, 1fr);grid-template-rows:20px 20px"><div id="a" style="grid-column:3;grid-row:2"></div><div id="b"></div><div id="c" style="grid-column:2 / 4"></div></div>"#,
    ),
    (
        "grid_negative_lines",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:repeat(3, 1fr);grid-template-rows:20px"><div id="a" style="grid-column:-2 / -1"></div><div id="b" style="grid-column:1 / -1;grid-row:2"></div></div>"#,
    ),
    (
        "grid_dense",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:repeat(3, 1fr);grid-auto-flow:row dense"><div id="a" style="height:20px"></div><div id="b" style="grid-column:span 2;height:20px"></div><div id="c" style="height:20px"></div></div>"#,
    ),
    (
        "grid_sparse",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:repeat(3, 1fr)"><div id="a" style="height:20px"></div><div id="b" style="grid-column:span 2;height:20px"></div><div id="c" style="grid-column:span 2;height:20px"></div><div id="d" style="height:20px"></div></div>"#,
    ),
    (
        "grid_flow_column",
        r#"<div id="r" style="display:grid;width:300px;grid-template-rows:20px 20px;grid-auto-flow:column"><div id="a"></div><div id="b"></div><div id="c"></div></div>"#,
    ),
    (
        "grid_auto_rows_implicit",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:1fr 1fr"><div id="a" style="height:20px"></div><div id="b" style="height:30px"></div><div id="c" style="height:10px"></div></div>"#,
    ),
    (
        "grid_align_items",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:1fr 1fr;grid-template-rows:60px;align-items:center"><div id="a" style="height:20px"></div><div id="b"></div></div>"#,
    ),
    (
        "grid_align_self",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:1fr 1fr;grid-template-rows:60px"><div id="a" style="height:20px;align-self:end"></div><div id="b" style="align-self:start;height:10px"></div></div>"#,
    ),
    (
        "grid_justify_content",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:50px 50px;justify-content:center"><div id="a" style="height:20px"></div><div id="b" style="height:20px"></div></div>"#,
    ),
    (
        "grid_justify_between",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:50px 50px 50px;justify-content:space-between"><div id="a" style="height:20px"></div><div id="b" style="height:20px"></div><div id="c" style="height:20px"></div></div>"#,
    ),
    (
        "grid_align_content",
        r#"<div id="r" style="display:grid;width:300px;height:200px;grid-template-rows:40px 40px;align-content:end"><div id="a"></div><div id="b"></div></div>"#,
    ),
    (
        "grid_align_content_between",
        r#"<div id="r" style="display:grid;width:300px;height:200px;grid-template-rows:40px 40px;align-content:space-between"><div id="a"></div><div id="b"></div></div>"#,
    ),
    (
        "grid_auto_track_content",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:auto auto;align-items:start"><div id="a" style="width:50px;height:20px"></div><div id="b" style="width:80px;height:20px"></div></div>"#,
    ),
    (
        "grid_fit_content_track",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:fit-content(60px) 1fr"><div id="a" style="width:100px;height:20px"></div><div id="b" style="height:20px"></div></div>"#,
    ),
    (
        "grid_shrink_wrap",
        r#"<div id="r" style="display:flex;align-items:flex-start"><div id="g" style="display:grid;grid-template-columns:auto auto;gap:5px;padding:4px"><div id="a" style="width:50px;height:20px"></div><div id="b" style="width:30px;height:10px"></div></div></div>"#,
    ),
    (
        "grid_pct_tracks",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:25% 50%"><div id="a" style="height:20px"></div><div id="b" style="height:20px"></div></div>"#,
    ),
    (
        "grid_margin_item",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:1fr 1fr;grid-template-rows:60px"><div id="a" style="margin:10px"></div><div id="b" style="margin-left:auto;width:40px;height:20px"></div></div>"#,
    ),
    (
        "grid_abs_child",
        r#"<div id="r" style="display:grid;width:300px;height:100px;position:relative;grid-template-columns:1fr 1fr"><div id="a" style="position:absolute;right:5px;top:5px;width:20px;height:20px"></div><div id="b" style="height:20px"></div></div>"#,
    ),
    (
        "grid_aspect_item",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:1fr 1fr;align-items:start"><div id="a" style="aspect-ratio:2"></div><div id="b" style="height:10px"></div></div>"#,
    ),
    (
        "grid_min_content_track",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:min-content 1fr"><div id="a" style="display:flex;flex-wrap:wrap"><div id="a1" style="width:30px;height:10px"></div><div id="a2" style="width:40px;height:10px"></div></div><div id="b" style="height:20px"></div></div>"#,
    ),
    (
        "grid_max_content_track",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:max-content 1fr"><div id="a" style="display:flex;flex-wrap:wrap"><div id="a1" style="width:30px;height:10px"></div><div id="a2" style="width:40px;height:10px"></div></div><div id="b" style="height:20px"></div></div>"#,
    ),
    // ---- text in flex and grid
    (
        "text_row",
        r#"<div id="r" style="display:flex;width:300px;gap:8px"><div id="a">Hello</div><div id="b">wide world</div></div>"#,
    ),
    (
        "text_row_center",
        r#"<div id="r" style="display:flex;width:300px;height:60px;align-items:center"><div id="a">Hello</div><div id="b" style="font-size:24px;line-height:30px">Big</div></div>"#,
    ),
    (
        "text_baseline",
        r#"<div id="r" style="display:flex;width:300px;align-items:baseline"><div id="a">Hello</div><div id="b" style="font-size:24px;line-height:30px">Big</div><div id="c" style="font-size:12px;line-height:14px">small</div></div>"#,
    ),
    (
        "text_wrap_narrow",
        r#"<div id="r" style="display:flex;width:80px;white-space:normal"><div id="a" style="white-space:normal">Hello wide words here</div></div>"#,
    ),
    (
        "text_wrap_grow",
        r#"<div id="r" style="display:flex;width:200px"><div id="a" style="white-space:normal;flex-grow:1">Hello wide words here that wrap</div><div id="b" style="width:60px;height:10px"></div></div>"#,
    ),
    (
        "text_wrap_shrink",
        r#"<div id="r" style="display:flex;width:120px"><div id="a" style="white-space:normal">Hello wide words</div><div id="b" style="white-space:normal">Hi there</div></div>"#,
    ),
    (
        "text_shrink_zero_sibling",
        r#"<div id="r" style="display:flex;width:200px"><div id="a" style="width:24px;height:24px;flex-shrink:0"></div><div id="b" style="white-space:normal">A label that is long enough to wrap twice over</div></div>"#,
    ),
    (
        "text_col_stretch",
        r#"<div id="r" style="display:flex;flex-direction:column;width:120px"><div id="a" style="white-space:normal">Hello wide words here</div><div id="b">Hi</div></div>"#,
    ),
    (
        "text_col_center",
        r#"<div id="r" style="display:flex;flex-direction:column;width:200px;align-items:center"><div id="a">Hello</div><div id="b" style="white-space:normal">Hello wide words that go on</div></div>"#,
    ),
    (
        "text_padding",
        r#"<div id="r" style="display:flex;align-items:flex-start"><div id="a" style="padding:6px;border-width:1px">Button</div><div id="b" style="padding-left:12px;padding-right:12px">Tab</div></div>"#,
    ),
    (
        "text_grid",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:auto 1fr;gap:6px"><div id="a">Name</div><div id="b">Value</div><div id="c">Longer label</div><div id="d" style="white-space:normal">A value long enough to wrap in its column of the grid</div></div>"#,
    ),
    (
        "text_grid_fr",
        r#"<div id="r" style="display:grid;width:200px;grid-template-columns:1fr 1fr"><div id="a" style="white-space:normal">Hello wide words here</div><div id="b">Hi</div></div>"#,
    ),
    (
        "text_min_content",
        r#"<div id="r" style="display:flex;align-items:flex-start"><div id="a" style="white-space:normal;width:min-content">Hello wide words</div></div>"#,
    ),
    (
        "text_max_content",
        r#"<div id="r" style="display:flex;width:100px;align-items:flex-start"><div id="a" style="white-space:normal;width:max-content">Hello wide words</div></div>"#,
    ),
    (
        "text_fit_content",
        r#"<div id="r" style="display:flex;width:100px;align-items:flex-start"><div id="a" style="white-space:normal;width:fit-content">Hello wide words</div></div>"#,
    ),
    (
        "text_nowrap_overflow",
        r#"<div id="r" style="display:flex;width:60px"><div id="a">Hello wide words</div><div id="b" style="width:20px;height:10px"></div></div>"#,
    ),
    (
        "text_overflow_hidden",
        r#"<div id="r" style="display:flex;width:60px"><div id="a" style="overflow:hidden">Hello wide words</div><div id="b" style="width:20px;height:10px"></div></div>"#,
    ),
    (
        "text_justify_between",
        r#"<div id="r" style="display:flex;width:300px;justify-content:space-between"><div id="a">Left</div><div id="b">Right</div></div>"#,
    ),
    (
        "text_wrap_row_chips",
        r#"<div id="r" style="display:flex;flex-wrap:wrap;width:150px;gap:4px"><div id="a" style="padding:4px">Alpha</div><div id="b" style="padding:4px">Beta</div><div id="c" style="padding:4px">Gamma</div><div id="d" style="padding:4px">Delta</div></div>"#,
    ),
    (
        "text_abs",
        r#"<div id="r" style="display:flex;width:300px;height:100px;position:relative"><div id="a" style="position:absolute;right:10px;top:10px">Badge</div></div>"#,
    ),
    (
        "text_abs_wrap",
        r#"<div id="r" style="display:flex;width:300px;height:100px;position:relative"><div id="a" style="position:absolute;left:10px;right:200px;top:10px;white-space:normal">Hello wide words</div></div>"#,
    ),
    (
        "text_line_height",
        r#"<div id="r" style="display:flex;flex-direction:column;align-items:flex-start"><div id="a" style="line-height:30px">Tall</div><div id="b" style="font-size:12px;line-height:16px">Small</div></div>"#,
    ),
    (
        "x_grow_basis_pct",
        r#"<div id="r" style="display:flex;width:400px"><div id="a" style="flex-basis:25%;flex-grow:1;height:10px"></div><div id="b" style="flex-basis:100px;flex-grow:3;height:10px"></div></div>"#,
    ),
    (
        "x_shrink_basis_pct_min",
        r#"<div id="r" style="display:flex;width:300px"><div id="a" style="flex-basis:80%;min-width:200px;height:10px"></div><div id="b" style="flex-basis:50%;height:10px"></div></div>"#,
    ),
    (
        "x_col_pct_height",
        r#"<div id="r" style="display:flex;flex-direction:column;width:100px;height:300px"><div id="a" style="height:50%"></div><div id="b" style="flex-grow:1"></div></div>"#,
    ),
    (
        "x_col_basis_pct",
        r#"<div id="r" style="display:flex;flex-direction:column;width:100px;height:300px"><div id="a" style="flex-basis:30%"></div><div id="b" style="flex-basis:250px"></div></div>"#,
    ),
    (
        "x_min_auto_nested",
        r#"<div id="r" style="display:flex;width:200px"><div id="a" style="flex-grow:1;display:flex"><div id="a1" style="width:300px;height:10px"></div></div><div id="b" style="width:50px;height:10px"></div></div>"#,
    ),
    (
        "x_min_auto_overflow_hidden",
        r#"<div id="r" style="display:flex;width:200px"><div id="a" style="flex-grow:1;display:flex;overflow:hidden"><div id="a1" style="width:300px;height:10px"></div></div><div id="b" style="width:50px;height:10px"></div></div>"#,
    ),
    (
        "x_min_auto_min_width_zero",
        r#"<div id="r" style="display:flex;width:200px"><div id="a" style="flex-grow:1;display:flex;min-width:0"><div id="a1" style="width:300px;height:10px"></div></div><div id="b" style="width:50px;height:10px"></div></div>"#,
    ),
    (
        "x_max_width_basis",
        r#"<div id="r" style="display:flex;width:400px"><div id="a" style="flex-basis:300px;max-width:150px;flex-grow:1;height:10px"></div><div id="b" style="flex-grow:1;height:10px"></div></div>"#,
    ),
    (
        "x_margin_shrink",
        r#"<div id="r" style="display:flex;width:200px"><div id="a" style="width:150px;margin:10px;height:10px"></div><div id="b" style="width:100px;height:10px"></div></div>"#,
    ),
    (
        "x_padding_shrink_floor",
        r#"<div id="r" style="display:flex;width:100px"><div id="a" style="width:100px;padding:40px"></div><div id="b" style="width:100px;height:10px"></div></div>"#,
    ),
    (
        "x_border_basis_zero",
        r#"<div id="r" style="display:flex;width:300px"><div id="a" style="flex-basis:0;flex-grow:1;border-width:10px"></div><div id="b" style="flex-basis:0;flex-grow:1;height:10px"></div></div>"#,
    ),
    (
        "x_padding_basis_zero_grow",
        r#"<div id="r" style="display:flex;width:300px"><div id="a" style="flex-basis:0;flex-grow:1;padding-left:50px;height:10px"></div><div id="b" style="flex-basis:0;flex-grow:1;height:10px"></div></div>"#,
    ),
    (
        "x_wrap_grow_lines",
        r#"<div id="r" style="display:flex;flex-wrap:wrap;width:300px;gap:10px"><div id="a" style="width:100px;flex-grow:1;height:10px"></div><div id="b" style="width:100px;flex-grow:1;height:10px"></div><div id="c" style="width:100px;flex-grow:1;height:10px"></div><div id="d" style="width:100px;flex-grow:1;height:10px"></div></div>"#,
    ),
    (
        "x_wrap_align_center_lines",
        r#"<div id="r" style="display:flex;flex-wrap:wrap;width:300px;height:200px;align-content:center;align-items:center"><div id="a" style="width:200px;height:20px"></div><div id="b" style="width:200px;height:40px"></div><div id="c" style="width:50px;height:10px"></div></div>"#,
    ),
    (
        "x_wrap_min_width",
        r#"<div id="r" style="display:flex;flex-wrap:wrap;width:300px"><div id="a" style="width:50%;min-width:200px;height:10px"></div><div id="b" style="width:50%;height:10px"></div></div>"#,
    ),
    (
        "x_wrap_margin_auto",
        r#"<div id="r" style="display:flex;flex-wrap:wrap;width:300px"><div id="a" style="width:120px;margin-left:auto;height:10px"></div><div id="b" style="width:120px;margin-left:auto;height:10px"></div><div id="c" style="width:120px;margin-left:auto;height:10px"></div></div>"#,
    ),
    (
        "x_col_wrap",
        r#"<div id="r" style="display:flex;flex-direction:column;flex-wrap:wrap;width:300px;height:100px"><div id="a" style="width:50px;height:40px"></div><div id="b" style="width:50px;height:40px"></div><div id="c" style="width:50px;height:40px"></div><div id="d" style="width:50px;height:40px"></div></div>"#,
    ),
    (
        "x_col_wrap_grow",
        r#"<div id="r" style="display:flex;flex-direction:column;flex-wrap:wrap;width:300px;height:100px"><div id="a" style="width:50px;height:40px;flex-grow:1"></div><div id="b" style="width:50px;height:40px;flex-grow:1"></div><div id="c" style="width:50px;height:40px;flex-grow:1"></div></div>"#,
    ),
    (
        "x_justify_end_margin",
        r#"<div id="r" style="display:flex;width:300px;justify-content:flex-end"><div id="a" style="width:50px;height:10px;margin-right:20px"></div><div id="b" style="width:30px;height:10px"></div></div>"#,
    ),
    (
        "x_align_end_margin",
        r#"<div id="r" style="display:flex;width:300px;height:100px;align-items:flex-end"><div id="a" style="width:50px;height:20px;margin-bottom:10px"></div><div id="b" style="width:30px;height:10px"></div></div>"#,
    ),
    (
        "x_align_stretch_min_max",
        r#"<div id="r" style="display:flex;width:300px;height:100px"><div id="a" style="width:50px;max-height:50px"></div><div id="b" style="width:50px;min-height:120px"></div></div>"#,
    ),
    (
        "x_align_center_padding",
        r#"<div id="r" style="display:flex;width:300px;height:100px;padding:10px;align-items:center"><div id="a" style="width:50px;height:20px"></div></div>"#,
    ),
    (
        "x_nested_grow_chain",
        r#"<div id="r" style="display:flex;width:400px"><div id="a" style="flex-grow:1;display:flex"><div id="b" style="flex-grow:1;height:10px"></div><div id="c" style="width:50px;height:10px"></div></div><div id="d" style="width:100px;height:10px"></div></div>"#,
    ),
    (
        "x_nested_col_stretch_row",
        r#"<div id="r" style="display:flex;flex-direction:column;width:300px"><div id="s" style="display:flex"><div id="a" style="flex-grow:1;height:10px"></div><div id="b" style="width:40px;height:10px"></div></div></div>"#,
    ),
    (
        "x_nested_pct_in_grow",
        r#"<div id="r" style="display:flex;width:400px"><div id="a" style="flex-grow:1;height:20px"><div id="a1" style="width:50%;height:10px"></div></div><div id="b" style="width:100px;height:10px"></div></div>"#,
    ),
    (
        "x_nested_pct_height_stretch",
        r#"<div id="r" style="display:flex;width:300px;height:200px"><div id="a" style="width:100px"><div id="a1" style="height:50%"></div></div><div id="b" style="width:50px"></div></div>"#,
    ),
    (
        "x_nested_pct_height_col_grow",
        r#"<div id="r" style="display:flex;flex-direction:column;width:300px;height:200px"><div id="a" style="flex-grow:1"><div id="a1" style="height:50%"></div></div><div id="b" style="height:50px"></div></div>"#,
    ),
    (
        "x_pct_margin_vertical",
        r#"<div id="r" style="display:flex;width:400px;align-items:flex-start"><div id="a" style="width:50px;height:10px;margin-top:10%"></div></div>"#,
    ),
    (
        "x_gap_pct_col",
        r#"<div id="r" style="display:flex;flex-direction:column;width:100px;height:200px;row-gap:10%"><div id="a" style="height:20px"></div><div id="b" style="height:20px"></div></div>"#,
    ),
    (
        "x_shrink_to_fit_nested_row",
        r#"<div id="r" style="display:flex;align-items:flex-start"><div id="s" style="display:flex;padding:5px;gap:5px"><div id="a" style="width:30px;height:10px"></div><div id="b" style="width:40px;height:10px"></div></div></div>"#,
    ),
    (
        "x_shrink_to_fit_col_in_row",
        r#"<div id="r" style="display:flex;width:300px;align-items:flex-start"><div id="s" style="display:flex;flex-direction:column;padding:5px"><div id="a" style="width:30px;height:10px"></div><div id="b" style="width:40px;height:10px"></div></div></div>"#,
    ),
    (
        "x_grow_in_shrink_to_fit",
        r#"<div id="r" style="display:flex;align-items:flex-start"><div id="s" style="display:flex"><div id="a" style="width:30px;flex-grow:1;height:10px"></div><div id="b" style="width:40px;height:10px"></div></div></div>"#,
    ),
    (
        "x_min_height_col_items",
        r#"<div id="r" style="display:flex;flex-direction:column;width:100px;min-height:100px"><div id="a" style="flex-grow:1"></div><div id="b" style="height:20px"></div></div>"#,
    ),
    (
        "x_max_height_col_shrink",
        r#"<div id="r" style="display:flex;flex-direction:column;width:100px;max-height:100px"><div id="a" style="height:80px"></div><div id="b" style="height:80px"></div></div>"#,
    ),
    (
        "x_max_width_row_shrink",
        r#"<div id="r" style="display:flex;max-width:150px"><div id="a" style="width:100px;height:10px"></div><div id="b" style="width:100px;height:10px"></div></div>"#,
    ),
    (
        "x_min_width_row_grow",
        r#"<div id="r" style="display:flex;min-width:250px;align-self:flex-start"><div id="a" style="width:50px;flex-grow:1;height:10px"></div><div id="b" style="width:50px;height:10px"></div></div>"#,
    ),
    (
        "x_abs_min_max",
        r#"<div id="r" style="display:flex;width:300px;height:200px;position:relative"><div id="a" style="position:absolute;width:50%;max-width:100px;height:10px"></div></div>"#,
    ),
    (
        "x_abs_left_right_width",
        r#"<div id="r" style="display:flex;width:300px;height:200px;position:relative"><div id="a" style="position:absolute;left:10px;right:10px;width:100px;height:10px"></div></div>"#,
    ),
    (
        "x_abs_top_bottom_child",
        r#"<div id="r" style="display:flex;width:300px;height:200px;position:relative"><div id="a" style="position:absolute;top:10px;bottom:10px;left:0"><div id="a1" style="width:40px;height:20px"></div></div></div>"#,
    ),
    (
        "x_abs_padding_border_box",
        r#"<div id="r" style="display:flex;width:300px;height:200px;position:relative;padding:20px;border-width:5px"><div id="a" style="position:absolute;top:0;left:0;width:10px;height:10px"></div><div id="b" style="position:absolute;right:0;bottom:0;width:10px;height:10px"></div></div>"#,
    ),
    (
        "x_abs_pct_height",
        r#"<div id="r" style="display:flex;width:300px;height:200px;position:relative"><div id="a" style="position:absolute;height:50%;top:10%;left:10%;width:10px"></div></div>"#,
    ),
    (
        "x_abs_margin_pct",
        r#"<div id="r" style="display:flex;width:300px;height:200px;position:relative"><div id="a" style="position:absolute;margin-left:10%;margin-top:10%;width:10px;height:10px"></div></div>"#,
    ),
    (
        "x_abs_static_col_center",
        r#"<div id="r" style="display:flex;flex-direction:column;width:300px;height:200px;position:relative;align-items:center"><div id="a" style="position:absolute;width:40px;height:10px"></div><div id="b" style="width:100px;height:20px"></div></div>"#,
    ),
    (
        "x_abs_static_justify_center",
        r#"<div id="r" style="display:flex;width:300px;height:100px;position:relative;justify-content:center;align-items:center"><div id="a" style="position:absolute;width:40px;height:10px"></div></div>"#,
    ),
    (
        "x_abs_margin_auto_center",
        r#"<div id="r" style="display:flex;width:300px;height:200px;position:relative"><div id="a" style="position:absolute;left:0;right:0;top:0;bottom:0;margin:auto;width:50px;height:30px"></div></div>"#,
    ),
    (
        "x_abs_shrink_to_fit_row",
        r#"<div id="r" style="display:flex;width:300px;height:200px;position:relative"><div id="a" style="position:absolute;display:flex;gap:5px;left:10px"><div id="a1" style="width:30px;height:10px"></div><div id="a2" style="width:20px;height:10px"></div></div></div>"#,
    ),
    (
        "x_relative_pct_offset",
        r#"<div id="r" style="display:flex;width:300px;height:200px"><div id="a" style="position:relative;top:10%;left:10%;width:20px;height:20px"></div></div>"#,
    ),
    (
        "x_relative_right_bottom",
        r#"<div id="r" style="display:flex;width:300px;height:200px"><div id="a" style="position:relative;right:10px;bottom:5px;width:20px;height:20px"></div></div>"#,
    ),
    (
        "x_grid_fr_min_content",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:1fr 1fr"><div id="a" style="width:250px;height:10px"></div><div id="b" style="height:10px"></div></div>"#,
    ),
    (
        "x_grid_minmax0_fr",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:minmax(0, 1fr) minmax(0, 1fr)"><div id="a" style="height:10px"><div id="a1" style="width:250px;height:10px"></div></div><div id="b" style="height:10px"></div></div>"#,
    ),
    (
        "x_grid_span_auto_tracks",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:auto auto;justify-content:start"><div id="a" style="width:30px;height:10px"></div><div id="b" style="width:40px;height:10px"></div><div id="c" style="grid-column:span 2;width:200px;height:10px"></div></div>"#,
    ),
    (
        "x_grid_span_fr",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:100px 1fr"><div id="a" style="grid-column:span 2;height:10px"></div><div id="b" style="height:10px"></div><div id="c" style="height:10px"></div></div>"#,
    ),
    (
        "x_grid_rows_fr_height",
        r#"<div id="r" style="display:grid;width:300px;height:300px;grid-template-rows:1fr 2fr;row-gap:30px"><div id="a"></div><div id="b"></div></div>"#,
    ),
    (
        "x_grid_auto_fill_fixed",
        r#"<div id="r" style="display:grid;width:350px;grid-template-columns:repeat(auto-fill, 100px);gap:10px"><div id="a" style="height:10px"></div><div id="b" style="height:10px"></div><div id="c" style="height:10px"></div><div id="d" style="height:10px"></div></div>"#,
    ),
    (
        "x_grid_auto_fit_middle",
        r#"<div id="r" style="display:grid;width:450px;grid-template-columns:repeat(auto-fit, minmax(100px, 1fr));column-gap:10px"><div id="a" style="height:10px"></div><div id="b" style="height:10px;grid-column:3"></div></div>"#,
    ),
    (
        "x_grid_span_end",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:repeat(4, 1fr)"><div id="a" style="grid-column:2 / span 2;height:10px"></div><div id="b" style="grid-column:span 2 / -1;height:10px"></div></div>"#,
    ),
    (
        "x_grid_justify_center_fixed",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:100px 100px;justify-content:center;column-gap:10px"><div id="a" style="height:10px"></div><div id="b" style="height:10px"></div></div>"#,
    ),
    (
        "x_grid_item_margin_auto",
        r#"<div id="r" style="display:grid;width:200px;grid-template-columns:200px;grid-template-rows:200px"><div id="a" style="margin:auto;width:50px;height:30px"></div></div>"#,
    ),
    (
        "x_grid_item_max_width",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:1fr 1fr"><div id="a" style="max-width:50px;height:10px"></div><div id="b" style="height:10px"></div></div>"#,
    ),
    (
        "x_grid_pct_item",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:200px 1fr;grid-template-rows:100px"><div id="a" style="width:50%;height:50%"></div><div id="b" style="height:10px"></div></div>"#,
    ),
    (
        "x_grid_nested",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:1fr 2fr;gap:10px"><div id="a" style="height:10px"></div><div id="g" style="display:grid;grid-template-columns:1fr 1fr;gap:4px"><div id="g1" style="height:10px"></div><div id="g2" style="height:10px"></div></div></div>"#,
    ),
    (
        "x_grid_fit_content_wide",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:fit-content(100px) 1fr"><div id="a" style="width:300px;height:10px"></div><div id="b" style="height:10px"></div></div>"#,
    ),
    (
        "x_grid_repeat_mixed",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:repeat(2, 50px 1fr)"><div id="a" style="height:10px"></div><div id="b" style="height:10px"></div><div id="c" style="height:10px"></div><div id="d" style="height:10px"></div></div>"#,
    ),
    (
        "x_grid_rows_auto_stretch",
        r#"<div id="r" style="display:grid;width:300px;height:300px;grid-template-columns:1fr"><div id="a" style="height:20px;align-self:start"></div><div id="b"></div></div>"#,
    ),
    (
        "x_grid_rows_auto_content_start",
        r#"<div id="r" style="display:grid;width:300px;height:300px;grid-template-columns:1fr;align-content:start"><div id="a" style="height:20px"></div><div id="b"></div></div>"#,
    ),
    (
        "x_grid_padding_border",
        r#"<div id="r" style="display:grid;width:300px;padding:10px;border-width:5px;grid-template-columns:1fr 1fr;gap:10px"><div id="a" style="height:10px"></div><div id="b" style="height:10px"></div></div>"#,
    ),
    (
        "x_grid_in_row_grow",
        r#"<div id="r" style="display:flex;width:400px"><div id="g" style="display:grid;flex-grow:1;grid-template-columns:1fr 1fr"><div id="g1" style="height:10px"></div><div id="g2" style="height:10px"></div></div><div id="b" style="width:100px;height:10px"></div></div>"#,
    ),
    (
        "x_grid_col_flow_dense",
        r#"<div id="r" style="display:grid;width:300px;grid-template-rows:20px 20px;grid-template-columns:repeat(3, 50px);grid-auto-flow:column dense"><div id="a"></div><div id="b" style="grid-row:span 2"></div><div id="c"></div></div>"#,
    ),
    (
        "x_grid_minmax_auto_fr",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:minmax(auto, 1fr) 100px"><div id="a" style="width:250px;height:10px"></div><div id="b" style="height:10px"></div></div>"#,
    ),
    (
        "x_grid_pct_gap",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:1fr 1fr;column-gap:10%"><div id="a" style="height:10px"></div><div id="b" style="height:10px"></div></div>"#,
    ),
    (
        "x_grid_overflow_track",
        r#"<div id="r" style="display:grid;width:100px;grid-template-columns:80px 80px"><div id="a" style="height:10px"></div><div id="b" style="height:10px"></div></div>"#,
    ),
    (
        "x_text_grow_wrap_pair",
        r#"<div id="r" style="display:flex;width:300px"><div id="a" style="flex-grow:1;white-space:normal">one two three four five six</div><div id="b" style="flex-grow:1;white-space:normal">seven eight</div></div>"#,
    ),
    (
        "x_text_min_width_zero",
        r#"<div id="r" style="display:flex;width:100px"><div id="a" style="min-width:0">overflowing words here</div><div id="b" style="width:30px;height:10px"></div></div>"#,
    ),
    (
        "x_text_grid_minmax0",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:minmax(0, 1fr) 100px"><div id="a">a long line of text that overflows</div><div id="b" style="height:10px"></div></div>"#,
    ),
    (
        "x_text_center_wrap",
        r#"<div id="r" style="display:flex;flex-direction:column;width:150px;align-items:center"><div id="a" style="white-space:normal">centered words that wrap</div></div>"#,
    ),
    (
        "x_text_padding_wrap",
        r#"<div id="r" style="display:flex;width:120px"><div id="a" style="padding:10px;white-space:normal">padded words that wrap</div></div>"#,
    ),
    (
        "x_text_abs_right",
        r#"<div id="r" style="display:flex;width:300px;height:100px;position:relative"><div id="a" style="position:absolute;right:0;bottom:0">corner</div></div>"#,
    ),
    (
        "x_text_grid_auto",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:auto 1fr;column-gap:8px"><div id="a">Label</div><div id="b" style="height:10px"></div></div>"#,
    ),
    (
        "x_text_row_end",
        r#"<div id="r" style="display:flex;width:300px;justify-content:flex-end;gap:4px"><div id="a">One</div><div id="b">Two</div></div>"#,
    ),
    (
        "x_text_col_end",
        r#"<div id="r" style="display:flex;flex-direction:column;width:300px;align-items:flex-end"><div id="a">One</div><div id="b">Twenty</div></div>"#,
    ),
    (
        "x_text_font_size_row",
        r#"<div id="r" style="display:flex;width:300px;align-items:flex-start"><div id="a" style="font-size:24px;line-height:30px">Big</div><div id="b" style="font-size:12px;line-height:14px">small</div></div>"#,
    ),
    (
        "y_width_under_padding",
        r#"<div id="r" style="display:flex;width:300px;align-items:flex-start"><div id="a" style="width:2px;height:2px;padding:6px 12px"></div><div id="b" style="width:10px;height:10px"></div></div>"#,
    ),
    (
        "y_height_under_padding_col",
        r#"<div id="r" style="display:flex;flex-direction:column;width:300px;align-items:flex-start"><div id="a" style="width:20px;height:2px;padding:8px"></div><div id="b" style="width:10px;height:10px"></div></div>"#,
    ),
    (
        "y_max_width_under_padding",
        r#"<div id="r" style="display:flex;width:300px;align-items:flex-start"><div id="a" style="max-width:10px;padding:0 20px;height:10px;flex-grow:1"></div><div id="b" style="width:10px;height:10px"></div></div>"#,
    ),
    (
        "y_width_under_border",
        r#"<div id="r" style="display:flex;width:300px;align-items:flex-start"><div id="a" style="width:4px;height:4px;border-width:5px"></div><div id="b" style="width:10px;height:10px"></div></div>"#,
    ),
    (
        "y_shrink_to_padding",
        r#"<div id="r" style="display:flex;width:50px"><div id="a" style="width:100px;padding:0 20px;height:10px"></div><div id="b" style="width:100px;height:10px"></div></div>"#,
    ),
    (
        "y_grow_padding_max",
        r#"<div id="r" style="display:flex;width:300px"><div id="a" style="flex-grow:1;padding-left:30px;max-width:100px;height:10px"></div><div id="b" style="flex-grow:1;height:10px"></div></div>"#,
    ),
    (
        "y_col_grow_padding",
        r#"<div id="r" style="display:flex;flex-direction:column;width:100px;height:200px"><div id="a" style="flex-grow:1;padding-top:40px"></div><div id="b" style="flex-grow:1"></div></div>"#,
    ),
    (
        "y_abs_under_padding",
        r#"<div id="r" style="display:flex;width:300px;height:100px;position:relative"><div id="a" style="position:absolute;width:2px;height:2px;padding:10px"></div></div>"#,
    ),
    (
        "y_grid_item_under_padding",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:100px 1fr;align-items:start"><div id="a" style="width:2px;height:2px;padding:10px"></div><div id="b" style="height:10px"></div></div>"#,
    ),
    (
        "z_width_min_content_row",
        r#"<div id="r" style="display:flex;width:300px;align-items:flex-start"><div id="a" style="width:min-content;display:flex;flex-wrap:wrap"><div id="k1" style="width:30px;height:10px"></div><div id="k2" style="width:50px;height:10px"></div></div><div id="b" style="width:20px;height:10px"></div></div>"#,
    ),
    (
        "z_width_max_content_col",
        r#"<div id="r" style="display:flex;flex-direction:column;width:60px;align-items:flex-start"><div id="a" style="width:max-content;display:flex"><div id="k1" style="width:30px;height:10px"></div><div id="k2" style="width:50px;height:10px"></div></div></div>"#,
    ),
    (
        "z_width_fit_content_narrow",
        r#"<div id="r" style="display:flex;flex-direction:column;width:60px;align-items:flex-start"><div id="a" style="width:fit-content;display:flex;flex-wrap:wrap"><div id="k1" style="width:30px;height:10px"></div><div id="k2" style="width:50px;height:10px"></div></div></div>"#,
    ),
    (
        "z_col_margin_auto_center",
        r#"<div id="r" style="display:flex;flex-direction:column;width:300px;height:200px"><div id="a" style="width:50px;height:20px;margin:auto"></div></div>"#,
    ),
    (
        "z_col_margin_top_auto",
        r#"<div id="r" style="display:flex;flex-direction:column;width:300px;height:200px"><div id="a" style="height:20px"></div><div id="b" style="height:20px;margin-top:auto"></div></div>"#,
    ),
    (
        "z_stretch_with_margins",
        r#"<div id="r" style="display:flex;width:300px;height:100px"><div id="a" style="width:50px;margin:10px"></div><div id="b" style="width:50px;margin-top:30px"></div></div>"#,
    ),
    (
        "z_col_stretch_with_margins",
        r#"<div id="r" style="display:flex;flex-direction:column;width:300px"><div id="a" style="height:20px;margin:0 15px"></div><div id="b" style="height:20px;margin-left:40px"></div></div>"#,
    ),
    (
        "z_grid_cell_flex_stretch",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:1fr 1fr;grid-template-rows:80px"><div id="a" style="display:flex"><div id="a1" style="flex-grow:1"></div><div id="a2" style="width:20px"></div></div><div id="b" style="height:10px"></div></div>"#,
    ),
    (
        "z_grid_in_flex_min_auto",
        r#"<div id="r" style="display:flex;width:200px"><div id="g" style="display:grid;grid-template-columns:150px 150px;flex-shrink:1"><div id="g1" style="height:10px"></div><div id="g2" style="height:10px"></div></div><div id="b" style="width:50px;height:10px"></div></div>"#,
    ),
    (
        "z_grid_item_pct_height",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:1fr;grid-template-rows:100px"><div id="a"><div id="a1" style="height:50%"></div></div></div>"#,
    ),
    (
        "z_abs_in_grid_item",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:1fr 1fr;grid-template-rows:80px"><div id="a" style="position:relative"><div id="a1" style="position:absolute;right:0;bottom:0;width:10px;height:10px"></div></div><div id="b" style="height:10px"></div></div>"#,
    ),
    (
        "z_flex_in_flex_col_grow",
        r#"<div id="r" style="display:flex;flex-direction:column;width:300px;height:200px"><div id="s" style="display:flex;flex-grow:1"><div id="a" style="flex-grow:1"></div><div id="b" style="width:30px"></div></div></div>"#,
    ),
    (
        "z_nested_col_grow_shrink",
        r#"<div id="r" style="display:flex;flex-direction:column;width:100px;height:100px"><div id="s" style="display:flex;flex-direction:column;flex-shrink:1;min-height:0"><div id="a" style="height:80px"></div><div id="b" style="height:80px"></div></div><div id="c" style="height:20px"></div></div>"#,
    ),
    (
        "z_wrap_percent_children",
        r#"<div id="r" style="display:flex;flex-wrap:wrap;width:300px"><div id="a" style="width:33.333%;height:10px"></div><div id="b" style="width:33.333%;height:10px"></div><div id="c" style="width:33.333%;height:10px"></div><div id="e" style="width:50%;height:10px"></div></div>"#,
    ),
    (
        "z_wrap_gap_percent",
        r#"<div id="r" style="display:flex;flex-wrap:wrap;width:300px;column-gap:10px;row-gap:5px"><div id="a" style="height:10px"></div><div id="b" style="width:145px;height:10px"></div><div id="c" style="width:145px;height:10px"></div><div id="e" style="width:145px;height:10px"></div></div>"#,
    ),
    (
        "z_row_align_self_center_margin",
        r#"<div id="r" style="display:flex;width:300px;height:100px"><div id="a" style="width:50px;height:20px;align-self:center;margin-top:20px"></div></div>"#,
    ),
    (
        "z_justify_center_margins",
        r#"<div id="r" style="display:flex;width:300px;justify-content:center"><div id="a" style="width:50px;height:10px;margin-left:30px"></div><div id="b" style="width:50px;height:10px"></div></div>"#,
    ),
    (
        "z_justify_evenly_gap",
        r#"<div id="r" style="display:flex;width:300px;justify-content:space-evenly;gap:20px"><div id="a" style="width:50px;height:10px"></div><div id="b" style="width:50px;height:10px"></div></div>"#,
    ),
    (
        "z_grid_justify_evenly",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:50px 50px;justify-content:space-evenly"><div id="a" style="height:10px"></div><div id="b" style="height:10px"></div></div>"#,
    ),
    (
        "z_grid_align_content_center_gap",
        r#"<div id="r" style="display:grid;width:300px;height:200px;grid-template-rows:40px 40px;row-gap:10px;align-content:center"><div id="a"></div><div id="b"></div></div>"#,
    ),
    (
        "z_grid_span_rows_auto",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:1fr 1fr"><div id="a" style="grid-row:span 2;height:100px"></div><div id="b" style="height:20px"></div><div id="c" style="height:20px"></div></div>"#,
    ),
    (
        "z_grid_minmax_max_content",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:minmax(50px, max-content) 1fr"><div id="a" style="width:120px;height:10px"></div><div id="b" style="height:10px"></div></div>"#,
    ),
    (
        "z_grid_fr_with_gap_and_fixed",
        r#"<div id="r" style="display:grid;width:310px;grid-template-columns:100px 1fr 2fr;column-gap:5px"><div id="a" style="height:10px"></div><div id="b" style="height:10px"></div><div id="c" style="height:10px"></div></div>"#,
    ),
    (
        "z_grid_rows_minmax",
        r#"<div id="r" style="display:grid;width:300px;height:300px;grid-template-columns:1fr;grid-template-rows:minmax(50px, 1fr) 100px"><div id="a"></div><div id="b"></div></div>"#,
    ),
    (
        "z_grid_item_margin_negative",
        r#"<div id="r" style="display:grid;width:300px;grid-template-columns:1fr 1fr"><div id="a" style="height:10px;margin-left:-10px"></div><div id="b" style="height:10px"></div></div>"#,
    ),
    (
        "z_row_negative_margin_shrink",
        r#"<div id="r" style="display:flex;width:200px"><div id="a" style="width:150px;height:10px;margin-right:-50px"></div><div id="b" style="width:100px;height:10px"></div></div>"#,
    ),
    (
        "z_col_gap_shrink",
        r#"<div id="r" style="display:flex;flex-direction:column;width:50px;height:100px;gap:20px"><div id="a" style="height:60px"></div><div id="b" style="height:60px"></div></div>"#,
    ),
    (
        "z_row_basis_auto_width_pct",
        r#"<div id="r" style="display:flex;width:300px"><div id="a" style="flex-basis:auto;width:40%;height:10px"></div><div id="b" style="flex-grow:1;height:10px"></div></div>"#,
    ),
    (
        "z_basis_pct_in_auto_row",
        r#"<div id="r" style="display:flex;align-items:flex-start"><div id="s" style="display:flex"><div id="a" style="flex-basis:50%;height:10px"></div><div id="b" style="width:40px;height:10px"></div></div></div>"#,
    ),
    (
        "z_min_width_pct_auto_parent",
        r#"<div id="r" style="display:flex;width:300px;align-items:flex-start"><div id="s" style="display:flex"><div id="a" style="min-width:50%;height:10px"></div><div id="b" style="width:40px;height:10px"></div></div></div>"#,
    ),
    (
        "z_text_flex_basis_zero",
        r#"<div id="r" style="display:flex;width:300px"><div id="a" style="flex-basis:0;flex-grow:1">Short</div><div id="b" style="flex-basis:0;flex-grow:1">A longer label</div></div>"#,
    ),
    (
        "z_text_grow_shrink_nowrap",
        r#"<div id="r" style="display:flex;width:120px"><div id="a" style="flex-grow:1">Hello</div><div id="b">A very long label</div></div>"#,
    ),
    (
        "z_text_min_content_column",
        r#"<div id="r" style="display:flex;flex-direction:column;width:min-content"><div id="a" style="white-space:normal">two words</div><div id="b" style="width:20px;height:10px"></div></div>"#,
    ),
    (
        "z_text_padding_border_box",
        r#"<div id="r" style="display:flex;width:300px;align-items:flex-start"><div id="a" style="padding:4px 8px;border-width:1px">Chip</div><div id="b" style="padding:4px 8px">Other</div></div>"#,
    ),
    (
        "t_table_auto_fr_auto",
        r#"<div id="g" style="display:grid;grid-template-columns:auto 1fr auto;width:400px"><div id="a">Name</div><div id="b">Description</div><div id="c">Size</div><div id="d">report.pdf</div><div id="e">Quarterly</div><div id="f">2 MB</div></div>"#,
    ),
    (
        "t_table_header_span",
        r#"<div id="g" style="display:grid;grid-template-columns:100px 1fr 80px;width:400px;column-gap:8px"><div id="h" style="grid-column:1 / -1;height:24px"></div><div id="a" style="height:10px"></div><div id="b" style="height:20px"></div><div id="c" style="height:15px"></div></div>"#,
    ),
    (
        "t_table_max_content_cols",
        r#"<div id="g" style="display:grid;grid-template-columns:max-content max-content 1fr;width:400px"><div id="a">Key</div><div id="b">Value here</div><div id="c">x</div><div id="d">Longer key</div><div id="e">v</div><div id="f">y</div></div>"#,
    ),
    (
        "t_table_rows_tallest",
        r#"<div id="g" style="display:grid;grid-template-columns:1fr 1fr 1fr;width:300px;row-gap:4px"><div id="a" style="height:10px"></div><div id="b" style="height:30px"></div><div id="c"></div><div id="d" style="height:5px"></div><div id="e"></div><div id="f" style="height:12px"></div></div>"#,
    ),
    (
        "t_table_wrapping_cell",
        r#"<div id="g" style="display:grid;grid-template-columns:80px 1fr;width:200px"><div id="a" style="white-space:normal">A label that wraps</div><div id="b">Value</div></div>"#,
    ),
    (
        "t_table_cell_flex",
        r#"<div id="g" style="display:grid;grid-template-columns:1fr 1fr;width:300px"><div id="a" style="display:flex"><div id="a1" style="flex-grow:1;height:10px"></div><div id="a2" style="width:30px;height:10px"></div></div><div id="b" style="height:20px"></div></div>"#,
    ),
    (
        "t_table_align_start",
        r#"<div id="g" style="display:grid;grid-template-columns:1fr 1fr;width:200px;align-items:start"><div id="a" style="height:10px"></div><div id="b" style="height:30px"></div></div>"#,
    ),
    (
        "t_table_padded_cells",
        r#"<div id="g" style="display:grid;grid-template-columns:auto auto;width:300px"><div id="a" style="padding:4px 8px">Cell</div><div id="b" style="padding:4px 8px">Other cell</div></div>"#,
    ),
    (
        "t_track_minmax_px_fr",
        r#"<div id="g" style="display:grid;grid-template-columns:minmax(100px, 1fr) minmax(50px, 2fr);width:240px"><div id="a" style="height:10px"></div><div id="b" style="height:10px"></div></div>"#,
    ),
    (
        "t_track_minmax_floor_wins",
        r#"<div id="g" style="display:grid;grid-template-columns:minmax(150px, 1fr) minmax(150px, 1fr);width:240px"><div id="a" style="height:10px"></div><div id="b" style="height:10px"></div></div>"#,
    ),
    (
        "t_track_fit_content",
        r#"<div id="g" style="display:grid;grid-template-columns:fit-content(100px) 1fr;width:400px"><div id="a" style="white-space:normal">A rather long label here</div><div id="b" style="height:10px"></div></div>"#,
    ),
    (
        "t_track_fit_content_short",
        r#"<div id="g" style="display:grid;grid-template-columns:fit-content(100px) 1fr;width:400px"><div id="a">Hi</div><div id="b" style="height:10px"></div></div>"#,
    ),
    (
        "t_track_min_content",
        r#"<div id="g" style="display:grid;grid-template-columns:min-content 1fr;width:400px"><div id="a" style="white-space:normal">two words</div><div id="b" style="height:10px"></div></div>"#,
    ),
    (
        "t_track_minmax_auto_max",
        r#"<div id="g" style="display:grid;grid-template-columns:minmax(auto, 100px) 1fr;width:400px"><div id="a" style="width:60px;height:10px"></div><div id="b" style="height:10px"></div></div>"#,
    ),
    (
        "t_track_minmax_minc_maxc",
        r#"<div id="g" style="display:grid;grid-template-columns:minmax(min-content, max-content) 1fr;width:400px"><div id="a" style="white-space:normal">some words</div><div id="b" style="height:10px"></div></div>"#,
    ),
    (
        "t_track_max_content_overflow",
        r#"<div id="g" style="display:grid;grid-template-columns:max-content max-content;width:100px"><div id="a" style="width:80px;height:10px"></div><div id="b" style="width:60px;height:10px"></div></div>"#,
    ),
    (
        "t_track_percent_mix",
        r#"<div id="g" style="display:grid;grid-template-columns:25% 1fr 50px;width:400px"><div id="a" style="height:10px"></div><div id="b" style="height:10px"></div><div id="c" style="height:10px"></div></div>"#,
    ),
    (
        "t_track_rows_minmax",
        r#"<div id="g" style="display:grid;grid-template-columns:100px;grid-template-rows:minmax(30px, auto) minmax(0, 50px);width:100px"><div id="a" style="height:10px"></div><div id="b" style="height:80px"></div></div>"#,
    ),
    (
        "t_track_rows_fr_definite",
        r#"<div id="g" style="display:grid;grid-template-rows:1fr 2fr;height:200px;width:100px;row-gap:20px"><div id="a"></div><div id="b"></div></div>"#,
    ),
    (
        "t_track_minmax_zero_fr_wide",
        r#"<div id="g" style="display:grid;grid-template-columns:minmax(0, 1fr) minmax(0, 1fr);width:200px"><div id="a" style="width:150px;height:10px"></div><div id="b" style="height:10px"></div></div>"#,
    ),
    (
        "t_track_fr_wide_content",
        r#"<div id="g" style="display:grid;grid-template-columns:1fr 1fr;width:200px"><div id="a" style="width:150px;height:10px"></div><div id="b" style="height:10px"></div></div>"#,
    ),
    (
        "s_scroll_block_children",
        r#"<div id="s" style="overflow:auto;width:200px;height:100px"><div id="a" style="height:80px"></div><div id="b" style="height:80px"></div></div>"#,
    ),
    (
        "s_scroll_flex_item_shrinks",
        r#"<div id="c" style="display:flex;flex-direction:column;width:200px;height:200px"><div id="h" style="height:40px"></div><div id="s" style="overflow:auto"><div id="a" style="height:400px"></div></div></div>"#,
    ),
    (
        "s_scroll_grows_in_column",
        r#"<div id="c" style="display:flex;flex-direction:column;width:200px;height:200px"><div id="h" style="height:40px"></div><div id="s" style="overflow:auto;flex-grow:1"><div id="a" style="height:20px"></div></div><div id="f" style="height:30px"></div></div>"#,
    ),
    (
        "s_scroll_nested",
        r#"<div id="o" style="overflow:auto;width:200px;height:150px"><div id="h" style="height:50px"></div><div id="i" style="overflow:auto;height:60px"><div id="a" style="height:300px"></div></div><div id="f" style="height:100px"></div></div>"#,
    ),
    (
        "s_scroll_padding",
        r#"<div id="s" style="overflow:auto;width:200px;height:100px;padding:10px"><div id="a" style="height:40px"></div><div id="b" style="height:200px"></div></div>"#,
    ),
    (
        "s_scroll_x_row",
        r#"<div id="s" style="display:flex;overflow:auto;width:200px"><div id="a" style="width:150px;flex-shrink:0;height:20px"></div><div id="b" style="width:150px;flex-shrink:0;height:20px"></div></div>"#,
    ),
    (
        "s_scroll_in_row_beside",
        r#"<div id="r" style="display:flex;width:300px;height:100px"><div id="n" style="width:80px"></div><div id="s" style="overflow:auto;flex-grow:1"><div id="a" style="height:300px"></div></div></div>"#,
    ),
    (
        "s_scroll_percent_child",
        r#"<div id="s" style="overflow:auto;width:200px;height:100px"><div id="a" style="height:50%"></div><div id="b" style="height:150px"></div></div>"#,
    ),
    (
        "i_text_inline_image",
        r#"<div id="r" style="display:flex;width:300px;align-items:flex-start"><div id="a">[img:16]Report</div><div id="b" style="width:10px;height:10px"></div></div>"#,
    ),
    (
        "i_text_image_middle",
        r#"<div id="r" style="display:flex;width:300px;align-items:flex-start"><div id="a">Open [img:16] file</div><div id="b" style="width:10px;height:10px"></div></div>"#,
    ),
    (
        "i_text_tall_image",
        r#"<div id="r" style="display:flex;width:300px;align-items:flex-start"><div id="a">[img:32]Tall</div><div id="b" style="width:10px;height:10px"></div></div>"#,
    ),
    (
        "i_text_image_wrap",
        r#"<div id="c" style="display:flex;flex-direction:column;width:120px"><div id="a" style="white-space:normal">Some words [img:16] and more words after</div></div>"#,
    ),
    (
        "i_text_image_end",
        r#"<div id="r" style="display:flex;width:300px;align-items:flex-start"><div id="a">Done[img:12]</div><div id="b" style="width:10px;height:10px"></div></div>"#,
    ),
    (
        "i_text_images_row_baseline",
        r#"<div id="r" style="display:flex;width:300px;align-items:baseline"><div id="a">[img:16]One</div><div id="b">Two</div></div>"#,
    ),
];
