//! What realistic text costs zgx-text through the whole renderer: shaped,
//! measured and laid out as a window draws it, in the bundled font (Latin,
//! Greek, Cyrillic, Hebrew and Arabic, all in DejaVu Sans, so no machine's
//! fallback fonts are reached and no bold or italic face is asked for).
//!
//! - `SCENE=chat`: a chat column of `MESSAGES` bubbles in mixed scripts, each
//!   a sender line (name and time, two runs) over a wrapped body, the column
//!   kept at its end; then `ARRIVE` more arrive, a frame each, as a
//!   conversation's do, and the window is dragged narrower and back over
//!   `DRAG` frames, every bubble wrapped again.
//! - `SCENE=rewrap`: an article of `PARAGRAPHS` long mixed-script paragraphs,
//!   its window dragged from 1000 points to 480 and back over `DRAG`
//!   frames: each frame breaks every paragraph's lines again at the new
//!   width and lays out those it shows.
//!
//! The gate runs it on wgpu's no-op backend (`ZGX_GPU_NOOP`), zgx-3d's wgpu
//! with that backend, as `scroll_glass_bench` is.
//! Run: ZGX_GPU_NOOP=1 cargo run --release -p zgx-3d --example text_window_bench
use zgx::{compose::prelude::*, scene::Color, style::rgb, widgets::Ui};
use zgx_gpu::GpuRenderer;

#[path = "../../zgx-script/examples/support/gate_marks.rs"]
mod gate_marks;
#[path = "../../zgx-desktop/examples/support/headless_font.rs"]
mod headless_font;

fn env(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// Sentences a conversation is made of, in the scripts DejaVu Sans holds:
/// plain prose, numbers and a link, accents, Greek, Cyrillic, and the
/// right-to-left Hebrew and Arabic, some mixed with Latin in one line.
const SENTENCES: &[&str] = &[
    "Can we move the review to Thursday afternoon?",
    "The build on the release branch is green again, so I tagged 0.3.0.",
    "I pushed the fix; the numbers are on https://example.com/zgx/pull/3276 if you want them.",
    "Lunch at 12:30? The usual place near the station, I booked a table for six.",
    "Le rendez-vous est déplacé à jeudi, à quatorze heures, dans la grande salle.",
    "Ça marche, je préviens l'équipe et je réserve la salle pour l'après-midi.",
    "Die Größe der Schrift ändert sich nicht, nur der Umbruch der Zeilen.",
    "Η συνάντηση μεταφέρθηκε για την Πέμπτη το απόγευμα, στις τρεις.",
    "Ευχαριστώ, θα το κοιτάξω αύριο το πρωί πριν από την παρουσίαση.",
    "Сборка на ветке релиза снова зелёная, можно выпускать сегодня вечером.",
    "Давайте обсудим это на созвоне — у меня есть пара вопросов по API.",
    "הפגישה נדחתה ליום חמישי אחר הצהריים, בשעה שלוש.",
    "תודה! אני אבדוק את זה מחר בבוקר ואחזור אליך.",
    "تم نقل الاجتماع إلى يوم الخميس بعد الظهر في الساعة الثالثة.",
    "شكرًا، سأراجع التقرير غدًا صباحًا وأرسل لك ملاحظاتي.",
    "The shekel price is ₪120 (about €30), and the invoice says «paid» — ✓ done.",
    "Release notes: version 0.3.0 ships the new layout, Версия 0.3.0, גרסה 0.3.0.",
    "Quick note: the Arabic label reads «إعدادات» and the Hebrew one «הגדרות».",
];
const NAMES: &[&str] = &[
    "Ada",
    "Zoë",
    "Ελένη",
    "Дмитрий",
    "נועה",
    "ليلى",
    "Mateo",
    "Jürgen",
];

/// A fixed sequence (no clock, no seed from outside): the same text every run.
struct Words(u64);
impl Words {
    fn next(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % n
    }
    /// `count` sentences, one after another.
    fn sentences(&mut self, count: usize) -> String {
        let mut out = String::new();
        for i in 0..count {
            if i > 0 {
                out.push(' ');
            }
            out.push_str(SENTENCES[self.next(SENTENCES.len())]);
        }
        out
    }
}

/// The text set that shows nothing (`set`).
const EMPTY: usize = 2;

struct Message {
    name: &'static str,
    time: String,
    body: String,
    mine: bool,
}

fn messages(seed: u64, count: usize) -> Vec<Message> {
    let mut words = Words(seed);
    (0..count)
        .map(|i| {
            // Mostly a sentence or two; now and then a long paragraph.
            let length = match words.next(10) {
                0 => 6 + words.next(5),
                1..=3 => 2 + words.next(2),
                _ => 1,
            };
            Message {
                name: NAMES[words.next(NAMES.len())],
                time: format!("{:02}:{:02}", 9 + i / 60 % 10, i % 60),
                body: words.sentences(length),
                mine: words.next(3) == 0,
            }
        })
        .collect()
}

fn bubble(message: &Message) -> View {
    let sender = rich_text()
        .child(text_span(message.name).text_color(rgb(0x7aa2f7)))
        .child(
            text_span(format!("  {}", message.time))
                .text_color(rgb(0x8b8b93))
                .text_size(12.),
        );
    let card = column()
        .gap(4.)
        .max_w(560.)
        .px(12.)
        .py(8.)
        .rounded(14.)
        .bg(if message.mine {
            Color(46, 64, 110, 255)
        } else {
            Color(34, 36, 44, 255)
        })
        .child(sender)
        .child(text(message.body.clone()).text_wrap(true).line_height(21.));
    let line = row().w_full();
    match message.mine {
        true => line.justify_end(),
        false => line.justify_start(),
    }
    .child(card)
}

fn main() {
    let scene = std::env::var("SCENE").unwrap_or_else(|_| "chat".into());
    let chat = match scene.as_str() {
        "chat" => true,
        "rewrap" => false,
        other => panic!("SCENE={other}: chat or rewrap"),
    };
    let (width, height) = if chat { (900., 760.) } else { (1000., 800.) };
    let scale = env("SCALE", 1) as f32;
    let drag = env("DRAG", 40);
    let mut ui = Ui::new(width, height);
    let mut gpu = GpuRenderer::new((width * scale) as u32, (height * scale) as u32).expect("GPU");
    gpu.set_scale_factor(scale);
    headless_font::font().install(&mut gpu.text_system().borrow_mut());
    gpu.install_text(&mut ui.scene.borrow_mut());

    let offset = ui.signal(0_f32);
    let shown = ui.signal(0_usize);
    // Which text it shows: a first, the same shape in other words, run whole
    // outside the count (`gate_marks`), then the counted one. The first
    // grows the scene's slots and the layout's and renderer's buffers to
    // their size, and loads the fonts and the glyphs, so where the heap
    // places a growing buffer (moved and copied, or grown where it lies)
    // and what a process does once are not counted: the count is what
    // text a window already open costs, new words shaped, measured and
    // laid out.
    let set = ui.signal(0_usize);
    let (count, arrive) = (env("MESSAGES", 120), env("ARRIVE", 30));
    let paragraphs = env("PARAGRAPHS", 24);
    let content = if chat {
        let sets = std::rc::Rc::new([
            messages(0x5eed, count + arrive),
            messages(0xc0ffee, count + arrive),
        ]);
        let (shown, set) = (shown.clone(), set.clone());
        let content = keyed(
            move || {
                let set = set.get();
                let shown = if set == EMPTY { 0 } else { shown.get() };
                (0..shown).map(|i| (set, i)).collect::<Vec<_>>()
            },
            move |(set, i), _| bubble(&sets[set][i]),
        );
        column().w_full().gap(10.).p(20.).child(content)
    } else {
        let article = |seed| {
            let mut words = Words(seed);
            (0..paragraphs)
                .map(|_| words.sentences(10))
                .collect::<Vec<_>>()
        };
        let sets = std::rc::Rc::new([article(0xa271c1e), article(0x7e47)]);
        let set = set.clone();
        let content = keyed(
            move || {
                let set = set.get();
                let shown = if set == EMPTY { 0 } else { paragraphs };
                (0..shown).map(|i| (set, i)).collect::<Vec<_>>()
            },
            move |(set, i), _| text(sets[set][i].clone()).text_wrap(true).line_height(22.),
        );
        column().w_full().gap(14.).px(48.).py(32.).child(content)
    };
    ui.mount(
        div()
            .w_full()
            .h_full()
            .bg(rgb(0x0f1115))
            .text_color(rgb(0xe8e8ea))
            .text_size(15.)
            .font_family(zgx_workload::FONT)
            .child(scroll(offset.clone()).w_full().h_full().child(content)),
    );
    let frame = |ui: &mut Ui, gpu: &mut GpuRenderer| {
        ui.prepare_frame();
        let report = ui.scene.borrow_mut().flush();
        if zgx_fingerprint::on() {
            zgx_fingerprint::frame(&ui.scene.borrow(), &report);
        }
        gpu.render(&ui.scene.borrow(), &report.damage)
            .expect("a frame")
            .instances
    };
    // A chat opens at its end, and stays there as messages arrive; then the
    // window's right edge is dragged in and back out, a step a frame.
    let narrow = if chat { 520. } else { 480. };
    let run = |ui: &mut Ui, gpu: &mut GpuRenderer, which: usize| {
        set.set(which);
        shown.set(if chat { count } else { 0 });
        offset.set(if chat { 1.0e7 } else { 0. });
        let mut instances = frame(ui, gpu);
        if chat {
            for n in count + 1..=count + arrive {
                shown.set(n);
                offset.set(1.0e7);
                instances += frame(ui, gpu);
            }
        }
        for step in 1..=drag {
            let t = step as f32 / drag as f32;
            let along = if t <= 0.5 { t * 2. } else { (1. - t) * 2. };
            let w = (width - (width - narrow) * along).round();
            ui.scene.borrow_mut().resize(w, height);
            gpu.resize((w * scale) as u32, (height * scale) as u32);
            if chat {
                offset.set(1.0e7);
            }
            instances += frame(ui, gpu);
        }
        instances
    };
    let text = gpu.text_cache();
    gate_marks::outside(|| {
        run(&mut ui, &mut gpu, 0);
        // Once narrow and taller, drawing more than any counted frame: the
        // renderer's lists, kept from frame to frame, grow in a frame that
        // draws the most yet, and whether the allocator moves them then
        // depends on the heap's layout.
        ui.scene.borrow_mut().resize(narrow, height * 1.5);
        gpu.resize((narrow * scale) as u32, (height * 1.5 * scale) as u32);
        frame(&mut ui, &mut gpu);
        ui.scene.borrow_mut().resize(width, height);
        gpu.resize((width * scale) as u32, (height * scale) as u32);
        // Emptied, as a window switching to another conversation is: the
        // counted text is made in the slots this one leaves, rather than
        // beside it (a keyed list makes the new before it drops the old).
        set.set(EMPTY);
        frame(&mut ui, &mut gpu);
    });
    let before = text.borrow().shaped;
    let instances = run(&mut ui, &mut gpu, 1);
    let shaped = text.borrow().shaped - before;
    assert!(shaped > 20, "{shaped} texts shaped by the text cache");
    println!(
        "text {scene}: {} scene nodes, {shaped} texts shaped, {instances} instances drawn",
        ui.scene.borrow().len()
    );
}
