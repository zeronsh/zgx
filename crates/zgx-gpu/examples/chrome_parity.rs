//! Chrome parity: the same scenes drawn by zgx's GPU renderer offscreen and,
//! as hand-written HTML and CSS, by headless Chrome, and how far apart they
//! are by category. `scripts/parity/run.py` drives it; see
//! docs/validation.md ("Chrome parity").
//!
//! `chrome_parity render <dir> <scale>` writes each scene's zgx picture
//! (`<name>@<scale>x.zgx.png`), its page (`<name>.html`) and `scenes.tsv`
//! (name, category, width, height). `chrome_parity diff <dir> <scale> <a>
//! <b>` compares the pictures tagged `a` with those tagged `b`
//! (`<name>@<scale>x.<tag>.png`) and prints a table by category: the mean
//! difference of a channel (0–255), the share of pixels any channel of which
//! is more than 2 apart, and the mean difference along edges (pixels within
//! a pixel of a change in `b`), where antialiasing, corners and the weight of
//! text show.
//!
//! `render` also writes `<name>@<scale>x.zgx.json`: where zgx laid out each
//! element given an id, in device pixels: its box (`[x, y, width, height]`)
//! and, for text, each line's baseline and each character's left edge (by
//! its index in the text). Each page, opened at `#geometry`, writes the same
//! from Chrome's layout; `run.py` compares the two.

#[path = "chrome_parity/scenes.rs"]
mod scenes;
use scenes::{GEIST, Scene, page, scenes};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use zgx::compose::prelude::*;
use zgx::widgets::Ui;
use zgx_gpu::GpuRenderer;

/// Where zgx laid out scene `name`'s elements `ids`, as JSON, in device
/// pixels: see the module's comment. Baselines are where the renderer draws
/// them: each text laid out again in `fonts` as it is drawn.
fn geometry(
    name: &str,
    ids: &[String],
    ui: &Ui,
    handle: &zgx::compose::ViewHandle,
    fonts: &std::cell::RefCell<cosmic_text::FontSystem>,
    scale: f32,
) -> String {
    let tree = ui.scene.borrow();
    let mut out = Vec::new();
    for id in ids {
        let node = handle
            .find(id)
            .unwrap_or_else(|| panic!("{name}: no element {id}"));
        let b = tree.bounds(node);
        let mut g = String::new();
        if !id.ends_with(".text") {
            let _ = write!(
                g,
                "\"box\":[{},{},{},{}]",
                b.x * scale,
                b.y * scale,
                b.width * scale,
                b.height * scale
            );
        }
        if let (
            Some(lines),
            zgx::scene::NodeKind::Text {
                text, font_size, ..
            },
        ) = (tree.text_lines(node), tree.kind(node))
        {
            let laid = zgx_gpu::text::ShapedText::with_font(
                &mut fonts.borrow_mut(),
                text.to_string(),
                *font_size,
                Some(b.width),
                tree.font(node),
            );
            let baselines: Vec<String> = laid
                .drawn_baselines(scale)
                .iter()
                .map(|y| format!("{}", (b.y * scale).round() + y))
                .collect();
            let mut glyphs = Vec::new();
            for line in &lines {
                // The scenes' text is ASCII: a byte is a character is a
                // grapheme, each of whose left edges `carets` holds.
                for (k, at) in line.range.clone().enumerate() {
                    glyphs.push(format!("\"{at}\":{}", line.carets[k] * scale));
                }
            }
            if !g.is_empty() {
                g.push(',');
            }
            let _ = write!(
                g,
                "\"lines\":[{}],\"glyphs\":{{{}}}",
                baselines.join(","),
                glyphs.join(",")
            );
        }
        out.push(format!("\"{id}\":{{{g}}}"));
    }
    format!("{{{}}}", out.join(","))
}

fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn render(dir: &std::path::Path, scale: f32) {
    std::fs::create_dir_all(dir).unwrap();
    let font = base64(GEIST);
    let mut index = String::new();
    // `run.py --only`: the scenes named, or of the categories named, or
    // whose names start with one ending in `*` (`text_*`); none, every one.
    let only = std::env::var("ZGX_PARITY_ONLY").unwrap_or_default();
    let wanted: Vec<&str> = only.split(',').filter(|s| !s.is_empty()).collect();
    let chosen = |scene: &Scene| {
        wanted.is_empty()
            || wanted.iter().any(|want| match want.strip_suffix('*') {
                Some(prefix) => scene.name.starts_with(prefix),
                None => scene.name == *want || scene.category == *want,
            })
    };
    for scene in scenes().into_iter().filter(chosen) {
        let (w, h) = (
            (scene.width * scale).round() as u32,
            (scene.height * scale).round() as u32,
        );
        let mut gpu = GpuRenderer::new(w, h).expect("a GPU adapter");
        if index.is_empty() {
            let info = gpu.adapter_info();
            eprintln!("zgx on {} ({:?})", info.name, info.backend);
        }
        gpu.set_scale_factor(scale);
        zgx_gpu::text::FontData::new(GEIST)
            .unwrap()
            .install(&mut gpu.text_system().borrow_mut());
        let mut ui = Ui::new(scene.width, scene.height);
        // As a window's host does: boxes on whole device pixels.
        ui.scene.borrow_mut().set_pixel_scale(scale);
        gpu.install_text(&mut ui.scene.borrow_mut());
        let handle = ui.mount(scene.view);
        ui.prepare_frame();
        let damage = ui.scene.borrow_mut().flush().damage;
        gpu.render(&ui.scene.borrow(), &damage).unwrap();
        let pixels = gpu.readback().unwrap();
        std::fs::write(
            dir.join(format!("{}@{scale}x.zgx.json", scene.name)),
            geometry(
                scene.name,
                &scene.ids,
                &ui,
                &handle,
                &gpu.text_system(),
                scale,
            ),
        )
        .unwrap();
        drop(handle);
        image::RgbaImage::from_raw(w, h, pixels)
            .unwrap()
            .save(dir.join(format!("{}@{scale}x.zgx.png", scene.name)))
            .unwrap();
        std::fs::write(
            dir.join(format!("{}.html", scene.name)),
            page(
                &Scene {
                    view: div(),
                    ..scene
                },
                &font,
            ),
        )
        .unwrap();
        let _ = writeln!(
            index,
            "{}\t{}\t{}\t{}",
            scene.name, scene.category, scene.width, scene.height
        );
    }
    std::fs::write(dir.join("scenes.tsv"), index).unwrap();
}

#[derive(Default)]
struct Tally {
    sum: f64,
    channels: f64,
    far: f64,
    pixels: f64,
    edge_sum: f64,
    edge_channels: f64,
}
impl Tally {
    fn add(&mut self, o: &Tally) {
        self.sum += o.sum;
        self.channels += o.channels;
        self.far += o.far;
        self.pixels += o.pixels;
        self.edge_sum += o.edge_sum;
        self.edge_channels += o.edge_channels;
    }
    fn row(&self) -> String {
        format!(
            "{:6.2} {:7.2}% {:6.2}",
            self.sum / self.channels.max(1.),
            100. * self.far / self.pixels.max(1.),
            self.edge_sum / self.edge_channels.max(1.)
        )
    }
}

/// How `a` differs from `b` (the reference, whose changes mark edges), RGB.
fn compare(a: &image::RgbaImage, b: &image::RgbaImage) -> Tally {
    let (w, h) = b.dimensions();
    assert_eq!(a.dimensions(), (w, h), "pictures of different sizes");
    let luma = |x: u32, y: u32| {
        let p = b.get_pixel(x, y).0;
        i32::from(p[0]) * 2 + i32::from(p[1]) * 5 + i32::from(p[2])
    };
    let mut t = Tally::default();
    for y in 0..h {
        for x in 0..w {
            let (p, q) = (a.get_pixel(x, y).0, b.get_pixel(x, y).0);
            let mut worst = 0;
            let mut sum = 0;
            for i in 0..3 {
                let d = p[i].abs_diff(q[i]);
                worst = worst.max(d);
                sum += u32::from(d);
            }
            t.sum += f64::from(sum);
            t.channels += 3.;
            t.pixels += 1.;
            if worst > 2 {
                t.far += 1.;
            }
            let here = luma(x, y);
            let mut edge = false;
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                if nx >= 0 && ny >= 0 && (nx as u32) < w && (ny as u32) < h {
                    edge |= (luma(nx as u32, ny as u32) - here).abs() > 16;
                }
            }
            if edge {
                t.edge_sum += f64::from(sum);
                t.edge_channels += 3.;
            }
        }
    }
    t
}

fn diff(dir: &std::path::Path, scale: &str, a: &str, b: &str) {
    let index = std::fs::read_to_string(dir.join("scenes.tsv")).unwrap();
    let mut by_category: BTreeMap<String, Tally> = BTreeMap::new();
    let mut all = Tally::default();
    println!(
        "{:<22} {:<10} {:>6} {:>8} {:>6}",
        "scene", "category", "mean", ">2/255", "edges"
    );
    for line in index.lines() {
        let mut f = line.split('\t');
        let (name, category) = (f.next().unwrap(), f.next().unwrap());
        let open = |tag: &str| {
            let path = dir.join(format!("{name}@{scale}x.{tag}.png"));
            image::open(&path)
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
                .to_rgba8()
        };
        let t = compare(&open(a), &open(b));
        println!("{name:<22} {category:<10} {}", t.row());
        by_category.entry(category.into()).or_default().add(&t);
        all.add(&t);
    }
    println!();
    for (category, t) in &by_category {
        println!("{:<22} {category:<10} {}", "", t.row());
    }
    println!("{:<22} {:<10} {}", "", "all", all.row());
}

fn main() {
    // macOS thickens text by its colour as AppKit draws it (font smoothing,
    // `text::smoothing`), and keeps that weight on purpose: Chrome draws
    // without it. The harness compares the rest, unsmoothed on both sides.
    zgx_gpu::text::set_font_smoothing(Some(false));
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["render", dir, scale] => render(dir.as_ref(), scale.parse().expect("a scale")),
        ["diff", dir, scale, a, b] => diff(dir.as_ref(), scale, a, b),
        _ => {
            eprintln!("chrome_parity render <dir> <scale> | diff <dir> <scale> <a> <b>");
            std::process::exit(2);
        }
    }
}
