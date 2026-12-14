//! `library_scroll_bench`'s library of papers written in Rust, row for
//! row: the twin its Luau and Odin (bindings/odin/examples/library) arms
//! are measured against. 2,000 papers in a list of fixed-height rows,
//! scrolled 600 points at a time, headless; each step mounts the rows that
//! come into view and lays out, as the others' steps do.
//! Run: cargo run --release -p zgx-script --example library_scroll_rust_bench
//! (`ROWS` sets the rows, `STEPS` the 600-point scrolls: 10.)
use std::rc::Rc;
use std::sync::Arc;
use zgx::{compose::prelude::*, reactive::Signal, svg::SvgData, widgets::Ui};

const ICON: &str =
    r#"<svg viewBox="0 0 16 16"><path d="M2 3h5l2 2h5v8H2z" fill="currentColor"/></svg>"#;
const CHIP: u32 = 0x2a2a2a;

struct Paper {
    id: String,
    kind: &'static str,
    title: String,
    authors: String,
    venue: String,
    year: u32,
    added: &'static str,
    notes: u32,
    tag: String,
    failed: bool,
}

fn next(seed: &mut u64, of: u64) -> u64 {
    *seed = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    (*seed >> 33) % of
}
fn words(seed: &mut u64, count: u64) -> String {
    let mut out = String::new();
    for w in 0..count {
        if w > 0 {
            out.push(' ');
        }
        for _ in 0..2 + next(seed, 9) {
            out.push((b'a' + next(seed, 26) as u8) as char);
        }
    }
    out
}

fn icon(svg_data: &Arc<SvgData>) -> View {
    svg("", svg_data.clone()).w(14.).h(14.).flex_shrink(0.)
}
fn cell(w: f32, kids: impl IntoIterator<Item = View>) -> View {
    row()
        .w(w)
        .h_full()
        .items_center()
        .gap(6.)
        .px(8.)
        .flex_shrink(0.)
        .children(kids)
}
fn chip(svg_data: &Arc<SvgData>, label: &str) -> View {
    row()
        .px(6.)
        .py(2.)
        .gap(4.)
        .rounded(8.)
        .bg(rgb(CHIP))
        .child(icon(svg_data))
        .child(text(label.to_owned()).text_size(11.))
}
fn title(p: &Rc<Paper>, renaming: Signal<String>) -> View {
    let mut line = row().gap(4.).items_center().child({
        let p = p.clone();
        let id = p.id.clone();
        switch_or_none(
            move || renaming.with(|r| *r == id),
            move |renamed, cx| {
                Some(match renamed {
                    true => text_input("", cx.state(p.title.clone())).w(220.),
                    false => text(p.title.clone()).text_size(13.).line_clamp(1),
                })
            },
        )
        .contents()
    });
    if p.failed {
        line = line.child(
            button()
                .child(text("Retry import").text_size(11.))
                .on_click(|| {}),
        );
    }
    column().flex_grow(1.).gap(2.).child(line).child(
        text(p.authors.clone())
            .text_size(11.)
            .line_clamp(1)
            .text_color(rgb(0x999999)),
    )
}
fn paper(p: &Rc<Paper>, renaming: Signal<String>, svg_data: &Arc<SvgData>) -> View {
    let notes = (p.notes > 0).then(|| {
        row()
            .gap(3.)
            .child(icon(svg_data))
            .child(text(p.notes.to_string()).text_size(11.))
    });
    row()
        .w_full()
        .h(36.)
        .hover(|s| s.bg(rgba(0xffffff10)))
        .child(cell(28., [icon(svg_data)]))
        .child(cell(320., [title(p, renaming)]))
        .child(cell(
            140.,
            [text(p.venue.clone()).text_size(12.).line_clamp(1)],
        ))
        .child(cell(60., [text(p.year.to_string()).text_size(12.)]))
        .child(cell(100., [text(p.added).text_size(12.)]))
        .child(cell(80., notes))
        .child(cell(180., [chip(svg_data, &p.tag), chip(svg_data, "pdf")]))
        .child(cell(28., [button().child(icon(svg_data)).on_click(|| {})]))
}
fn loading_more() -> View {
    row()
        .w_full()
        .h(36.)
        .items_center()
        .px(12.)
        .child(text("Loading more…").text_size(12.))
}
fn placeholder() -> View {
    let bar = |w: f32, h: f32| div().w(w).h(h).rounded(3.).bg(rgb(CHIP));
    row()
        .w_full()
        .h(36.)
        .gap(12.)
        .px(12.)
        .items_center()
        .child(bar(14., 14.))
        .child(bar(220., 10.))
        .child(bar(120., 10.))
        .child(bar(60., 10.))
}

fn main() {
    let env = |name: &str, default: usize| {
        std::env::var(name)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    };
    let (count, steps) = (env("ROWS", 2000), env("STEPS", 10));
    let mut seed = 7_u64;
    let papers: Rc<Vec<Rc<Paper>>> = Rc::new(
        (0..count)
            .map(|i| {
                let title = words(&mut seed, 6);
                let authors = words(&mut seed, 4);
                let venue = words(&mut seed, 2);
                let year = 1990 + next(&mut seed, 35) as u32;
                let notes = next(&mut seed, 3) as u32;
                let tag = words(&mut seed, 1);
                Rc::new(Paper {
                    id: format!("p{i}"),
                    kind: "row",
                    title,
                    authors,
                    venue,
                    year,
                    added: "12 Nov 2026",
                    notes,
                    tag,
                    // One failed import, near the top.
                    failed: i == 3,
                })
            })
            .collect(),
    );
    let mut ui = Ui::new(1000., 700.);
    let services = zgx_gpu::TextServices::new();
    services.install(&mut ui.scene.borrow_mut());
    ui.scene.borrow_mut().fonts_replaced();
    let renaming = ui.signal(String::new());
    let offset = ui.signal(0_f32);
    let svg_data = Arc::new(SvgData::new(ICON.as_bytes()).expect("the icon"));
    let list = {
        let papers = papers.clone();
        virtual_list(
            offset.clone(),
            36.,
            2,
            move || count,
            |index| index,
            move |_, index, _| {
                let p = &papers[index];
                match p.kind {
                    "more" => loading_more(),
                    "placeholder" => placeholder(),
                    _ => paper(p, renaming.clone(), &svg_data),
                }
            },
        )
        .id("library")
        .w_full()
        .h_full()
    };
    ui.mount(list);
    for _ in 0..5 {
        ui.prepare_frame();
    }
    for _ in 0..steps {
        offset.set(offset.get() + 600.);
        ui.prepare_frame();
    }
    let nodes = ui.scene.borrow().len();
    eprintln!(
        "library_scroll_rust_bench: {count} rows, {steps} scrolls of 600 pt, {nodes} nodes now"
    );
}
