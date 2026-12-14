//! The breadth of text: the system font and Geist across weights and sizes,
//! italic and synthetic bold and italic, CJK and colour emoji, mixed scripts
//! and their fallback, right to left and bidi, alignment and tabs, wrapping
//! at narrow widths and long words, and text on colours and translucent.
//! Each line is set at an explicit line height, so its baseline compares
//! how the text is drawn rather than what `normal` means (`line_height_*`
//! scenes compare that).
use super::*;
use zgx::scene::Direction;
use zgx::text_layout::{FontFamily, FontFeatures, TextAlign, TextTransform, WhiteSpace};

/// How a run of text is set, in both.
#[derive(Clone, Copy)]
struct Face {
    /// A family by name; `None` is zgx's default sans-serif, CSS's `system-ui`.
    family: Option<&'static str>,
    size: f32,
    weight: u16,
    italic: bool,
    line: f32,
    color: Color,
}
fn geist(size: f32, weight: u16) -> Face {
    Face {
        family: Some("Geist"),
        size,
        weight,
        italic: false,
        line: (size * 1.4).round(),
        color: INK,
    }
}
fn system(size: f32, weight: u16) -> Face {
    Face {
        family: None,
        ..geist(size, weight)
    }
}
impl Face {
    fn italic(self) -> Self {
        Face {
            italic: true,
            ..self
        }
    }
    fn color(self, color: Color) -> Self {
        Face { color, ..self }
    }
    fn family(self, family: &'static str) -> Self {
        Face {
            family: Some(family),
            ..self
        }
    }
}

/// What else a block of text says.
#[derive(Clone, Copy, Default)]
struct Block {
    align: Option<TextAlign>,
    rtl: bool,
    lang: Option<&'static str>,
    /// Tabs and spaces kept (`white-space: pre-wrap`).
    pre: bool,
    /// Words kept whole (`overflow-wrap: normal`, CSS's default): zgx's
    /// own breaks a word too wide for any line.
    keep_words: bool,
    /// The case its letters are drawn in (`text-transform`).
    transform: Option<TextTransform>,
    opacity: Option<f32>,
    /// Families tried, in order, for what the face lacks, before the
    /// platform's own fallback.
    fallbacks: &'static [&'static str],
    /// How its spaces and line breaks are kept, whether it wraps, and
    /// CSS's `white-space` for both.
    white_space: Option<(WhiteSpace, bool, &'static str)>,
    /// Lines clamped with an ellipsis (1: one line, CSS's `nowrap` and
    /// `text-overflow`; more: `-webkit-line-clamp`).
    clamp: Option<u32>,
    /// A text shadow: x, y, CSS's blur radius (twice zgx's sigma), colour.
    shadow: Option<(f32, f32, f32, Color)>,
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Text at (`x`, `y`), `w` wide, wrapping, set in `face` as `block` says.
fn set(x: f32, y: f32, w: f32, value: &str, face: Face, block: Block) -> (View, String) {
    let mut v = text(value)
        .absolute()
        .left(x)
        .top(y)
        .w(w)
        .text_wrap(true)
        .font_weight(face.weight)
        .text_size(face.size)
        .line_height(face.line)
        .text_color(face.color);
    let mut family = match face.family {
        Some(name) => {
            v = v.font_family(name);
            format!("'{name}'")
        }
        None => "system-ui".into(),
    };
    if !block.fallbacks.is_empty() {
        let list: Vec<FontFamily> = block.fallbacks.iter().map(|&n| n.into()).collect();
        v = v.font_fallbacks(list);
        for name in block.fallbacks {
            let _ = write!(family, ",'{name}'");
        }
    }
    // A named family ends in a generic one, as a page's does: what it lacks
    // is the browser's fallback from there. On Linux first the system's
    // face, as zgx-dom writes it (`dom.rs`) and zgx falls back: DejaVu Sans,
    // Chrome's `system-ui` there, where its `sans-serif` is Arial (Liberation
    // Sans) and draws emoji in colour where DejaVu's are black. On macOS
    // `system-ui` is SF, where zgx's text falls back as Chrome's
    // `sans-serif` (Helvetica) does (text_scripts_mixed 0.00 to 3.1).
    if face.family.is_some() {
        family.push_str(if cfg!(target_os = "linux") {
            ",system-ui,sans-serif"
        } else {
            ",sans-serif"
        });
    }
    let mut style = format!(
        // zgx breaks a word too long for its line, as zgx-dom writes it.
        "position:absolute;left:{x}px;top:{y}px;width:{w}px;overflow-wrap:anywhere;font:{}{} {}px/{}px {family};color:{}",
        if face.italic { "italic " } else { "" },
        face.weight,
        face.size,
        face.line,
        css(face.color)
    );
    if face.italic {
        v = v.italic(true);
    }
    if let Some(align) = block.align {
        v = v.text_align(align);
        // CSS's word is the variant's (`Start`: `start`).
        let name = format!("{align:?}").to_lowercase();
        let _ = write!(style, ";text-align:{name}");
    }
    if block.rtl {
        v = v.direction(Direction::Rtl);
        style.push_str(";direction:rtl");
    }
    let mut attrs = String::new();
    if let Some(lang) = block.lang {
        v = v.lang(lang);
        let _ = write!(attrs, " lang=\"{lang}\"");
    }
    if block.pre {
        style.push_str(";white-space:pre-wrap");
    }
    if block.keep_words {
        v = v.font_features(FontFeatures::default().with_keep_words(true));
        style.push_str(";overflow-wrap:normal");
    }
    if let Some(transform) = block.transform {
        v = v.font_features(FontFeatures::default().with_text_transform(transform));
        // CSS's word is the variant's (`Uppercase`: `uppercase`).
        let name = format!("{transform:?}").to_lowercase();
        let _ = write!(style, ";text-transform:{name}");
    }
    if let Some((white_space, wrap, name)) = block.white_space {
        v = v
            .font_features(FontFeatures::default().with_white_space(white_space))
            .text_wrap(wrap);
        let _ = write!(style, ";white-space:{name}");
    }
    if let Some(lines) = block.clamp {
        v = v
            .line_clamp(lines)
            .text_overflow(zgx::text_layout::TextOverflow::Ellipsis);
        if lines == 1 {
            style.push_str(";white-space:nowrap;overflow:hidden;text-overflow:ellipsis");
        } else {
            let _ = write!(
                style,
                ";display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:{lines};overflow:hidden"
            );
        }
    }
    if let Some((x, y, blur, color)) = block.shadow {
        v = v.text_shadow(x, y, blur / 2., color);
        let _ = write!(style, ";text-shadow:{x}px {y}px {blur}px {}", css(color));
    }
    if let Some(opacity) = block.opacity {
        v = v.opacity(opacity);
        let _ = write!(style, ";opacity:{opacity}");
    }
    (
        v,
        format!("<div style=\"{style}\"{attrs}>{}</div>", escape(value)),
    )
}
fn plain(x: f32, y: f32, w: f32, value: &str, face: Face) -> (View, String) {
    set(x, y, w, value, face, Block::default())
}
/// Text at (`x`, `y`) in a generic `family`, written for Chrome as zgx's DOM
/// writes it (`zgx::dom`'s `family_css`).
fn generic(x: f32, y: f32, value: &str, family: FontFamily, size: f32) -> (View, String) {
    let list = match family {
        FontFamily::Serif => "serif",
        FontFamily::Monospace => "ui-monospace,SFMono-Regular,Menlo,Consolas,monospace",
        _ => "system-ui,-apple-system,'Segoe UI',sans-serif",
    };
    let line = (size * 1.4).round();
    let v = text(value)
        .absolute()
        .left(x)
        .top(y)
        .w(400.)
        .text_wrap(true)
        .font_family(family)
        .text_size(size)
        .line_height(line)
        .text_color(INK);
    let html = format!(
        "<div style=\"position:absolute;left:{x}px;top:{y}px;width:400px;font:400 {size}px/{line}px {list};color:{}\">{}</div>",
        css(INK),
        escape(value)
    );
    (v, html)
}

const WEIGHTS: [u16; 9] = [100, 200, 300, 400, 500, 600, 700, 800, 900];
const SIZES: [f32; 10] = [9., 10., 11., 12., 13., 14., 16., 18., 20., 24.];
const DISPLAY: [f32; 4] = [28., 36., 48., 72.];

/// One line per weight, at 15 px.
fn weights(name: &'static str, face: fn(f32, u16) -> Face) -> Scene {
    let items = WEIGHTS
        .iter()
        .enumerate()
        .map(|(k, &weight)| {
            plain(
                10.,
                8. + 22. * k as f32,
                400.,
                &format!("Weight {weight}: Sphinx of black quartz, judge my vow"),
                face(15., weight),
            )
        })
        .collect();
    scene(name, "text", (420., 214.), PAPER, items)
}
/// One line per size from 9 to 24 px, at 400.
fn sizes(name: &'static str, face: fn(f32, u16) -> Face) -> Scene {
    let mut y = 6.;
    let items = SIZES
        .iter()
        .map(|&size| {
            let f = face(size, 400);
            let item = plain(
                10.,
                y,
                440.,
                &format!("{size} px: Sphinx of black quartz, judge my vow"),
                f,
            );
            y += f.line;
            item
        })
        .collect();
    scene(name, "text", (460., y + 6.), PAPER, items)
}
/// Display sizes, 28 to 72 px, at 600.
fn display(name: &'static str, face: fn(f32, u16) -> Face) -> Scene {
    let mut y = 4.;
    let items = DISPLAY
        .iter()
        .map(|&size| {
            let f = face(size, 600);
            let item = plain(10., y, 440., &format!("Quartz {size}"), f);
            y += f.line;
            item
        })
        .collect();
    scene(name, "text", (460., y + 4.), PAPER, items)
}

pub(super) fn scenes() -> Vec<Scene> {
    let red = Color(220, 38, 38, 255);
    let yellow = Color(250, 204, 21, 255);
    let green = Color(22, 163, 74, 255);
    let wash = Color(243, 244, 246, 255);
    // Hebrew and Arabic in faces named in both: which face a family
    // without them falls back to is `text_scripts_mixed`'s to compare
    // (Chrome's headless shell takes Times New Roman for both).
    const SEMITIC: &[&str] = &["Arial Hebrew", "Geeza Pro"];
    let named = Block {
        fallbacks: SEMITIC,
        ..Block::default()
    };
    let rtl = Block { rtl: true, ..named };
    vec![
        weights("text_weights_geist", geist),
        weights("text_weights_system", system),
        sizes("text_sizes_geist", geist),
        sizes("text_sizes_system", system),
        display("text_display_geist", geist),
        display("text_display_system", system),
        // Geist has no italic: Chrome slants it (synthetic oblique), as
        // zgx must. The system font has a true italic.
        scene(
            "text_italic",
            "text",
            (420., 160.),
            PAPER,
            vec![
                plain(10., 8., 400., PANGRAM, geist(15., 400).italic()),
                plain(10., 32., 400., PANGRAM, geist(15., 700).italic()),
                plain(10., 56., 400., PANGRAM, system(15., 400).italic()),
                plain(10., 80., 400., PANGRAM, system(15., 700).italic()),
                plain(10., 106., 400., "Slanted 28", geist(28., 400).italic()),
            ],
        ),
        // A family of one regular face (`GEIST_SINGLE`), the same on every
        // platform: Chrome emboldens it for 700 and slants it for italic.
        scene(
            "text_synthetic",
            "text",
            (420., 150.),
            PAPER,
            vec![
                plain(
                    10.,
                    8.,
                    400.,
                    PANGRAM,
                    system(14., 400).family("Geist Single"),
                ),
                plain(
                    10.,
                    32.,
                    400.,
                    PANGRAM,
                    system(14., 700).family("Geist Single"),
                ),
                plain(
                    10.,
                    56.,
                    400.,
                    PANGRAM,
                    system(14., 700).family("Geist Single").italic(),
                ),
                plain(
                    10.,
                    84.,
                    400.,
                    "Bold 24",
                    system(24., 700).family("Geist Single"),
                ),
                plain(
                    210.,
                    84.,
                    200.,
                    "Both 24",
                    system(24., 700).family("Geist Single").italic(),
                ),
            ],
        ),
        // Known, accepted at 2x: Chrome lays text out at the device's size
        // and takes PingFang's Display cut there (narrower advances); zgx
        // lays text out at one size for every scale, as at 1x.
        scene(
            "text_cjk",
            "text",
            (420., 170.),
            PAPER,
            vec![
                set(
                    10.,
                    8.,
                    400.,
                    "中文排版测试：汉字与标点。",
                    system(16., 400),
                    Block {
                        lang: Some("zh-Hans"),
                        ..Block::default()
                    },
                ),
                set(
                    10.,
                    36.,
                    400.,
                    "日本語の文章、ひらがなとカタカナ。",
                    system(16., 400),
                    Block {
                        lang: Some("ja"),
                        ..Block::default()
                    },
                ),
                set(
                    10.,
                    64.,
                    400.,
                    "한국어 문장과 띄어쓰기 테스트.",
                    system(16., 400),
                    Block {
                        lang: Some("ko"),
                        ..Block::default()
                    },
                ),
                set(
                    10.,
                    92.,
                    400.,
                    "漢字の見出し 24",
                    system(24., 600),
                    Block {
                        lang: Some("ja"),
                        ..Block::default()
                    },
                ),
                set(
                    10.,
                    130.,
                    400.,
                    "Geist 和 中文 mixed かな",
                    geist(16., 400),
                    Block {
                        lang: Some("zh-Hans"),
                        ..Block::default()
                    },
                ),
            ],
        ),
        // Known, accepted at 1x: Apple Color Emoji's advance follows the
        // device size in Chrome (its bitmap strikes); zgx lays out at one
        // size for every scale, as Chrome's at 2x.
        scene(
            "text_emoji",
            "text",
            (420., 130.),
            PAPER,
            vec![
                plain(
                    10.,
                    8.,
                    400.,
                    "Ship it 🚀 done ✅ thumbs 👍🏽",
                    geist(16., 400),
                ),
                plain(10., 36., 400., "System 🎉 party 🧪 lab", system(16., 400)),
                plain(10., 66., 400., "🇯🇵 👨‍👩‍👧 ❤️ 🎉 😀", geist(32., 400)),
            ],
        ),
        {
            let mut x = 10.;
            let items = [12., 16., 20., 24., 32., 48.]
                .into_iter()
                .map(|size| {
                    let f = geist(size, 400);
                    let item = plain(x, 8., size * 4., "A😀B", f);
                    x += size * 3.5;
                    item
                })
                .collect();
            scene("text_emoji_sizes", "text", (x + 10., 84.), PAPER, items)
        },
        // The generic families, as zgx's DOM writes them: on Linux Chrome's
        // serif and monospace are its own preferences (Times New Roman,
        // Courier New), its sans-serif and system-ui fontconfig's.
        {
            let mut y = 6.;
            let mut items = Vec::new();
            for family in [
                FontFamily::SansSerif,
                FontFamily::Serif,
                FontFamily::Monospace,
            ] {
                for size in [13., 20.] {
                    items.push(generic(
                        10.,
                        y,
                        "Sphinx of black quartz 0123",
                        family.clone(),
                        size,
                    ));
                    y += (size * 1.4_f32).round() + 4.;
                }
            }
            scene(
                "text_generic_families",
                "text",
                (420., y + 4.),
                PAPER,
                items,
            )
        },
        // Scripts Geist lacks, taken from the system's fallback in order.
        // Known, accepted: Chrome takes Core Text's cascade for a web font,
        // Times New Roman for Greek, Hebrew and Arabic (Helvetica for
        // Georgian); zgx takes the system font's faces, sans beside a sans.
        scene(
            "text_scripts_mixed",
            "text",
            (420., 120.),
            PAPER,
            vec![
                plain(10., 8., 400., "Latin Ελληνικά Кириллица", geist(16., 400)),
                plain(10., 36., 400., "हिन्दी ไทย ქართული Հայերեն", geist(16., 400)),
                plain(
                    10.,
                    64.,
                    400.,
                    "Geist then עברית and العربية",
                    geist(16., 400),
                ),
                plain(
                    10.,
                    92.,
                    400.,
                    "System: Ελληνικά Кириллица ไทย",
                    system(14., 400),
                ),
            ],
        ),
        scene(
            "text_rtl",
            "text",
            (420., 150.),
            PAPER,
            vec![
                set(
                    10.,
                    8.,
                    400.,
                    "שלום עולם, זהו טקסט בעברית.",
                    system(16., 400),
                    rtl,
                ),
                set(
                    10.,
                    36.,
                    400.,
                    "مرحبا بالعالم، هذا نص عربي.",
                    system(16., 400),
                    rtl,
                ),
                set(
                    10.,
                    64.,
                    200.,
                    "טקסט ארוך יותר שנשבר לכמה שורות בתוך תיבה צרה.",
                    system(14., 400),
                    rtl,
                ),
                set(
                    220.,
                    64.,
                    190.,
                    "نص عربي أطول ينكسر إلى عدة أسطر داخل صندوق ضيق.",
                    system(14., 400),
                    rtl,
                ),
            ],
        ),
        scene(
            "text_bidi",
            "text",
            (420., 130.),
            PAPER,
            vec![
                set(
                    10.,
                    8.,
                    400.,
                    "Order 42: שלום עולם (3 items) shipped.",
                    system(15., 400),
                    named,
                ),
                set(
                    10.,
                    36.,
                    400.,
                    "ההזמנה ABC-123 נשלחה היום (2 פריטים).",
                    system(15., 400),
                    rtl,
                ),
                set(
                    10.,
                    64.,
                    400.,
                    "السعر 120 دولار، و Geist 3.5 كذلك.",
                    system(15., 400),
                    rtl,
                ),
                set(
                    10.,
                    92.,
                    400.,
                    "Mixed: 12 עברית 34 English!",
                    geist(15., 400),
                    named,
                ),
            ],
        ),
        {
            let para = "Lines of this short paragraph align as asked.";
            let aligned = |x: f32, y: f32, align: TextAlign| {
                set(
                    x,
                    y,
                    190.,
                    para,
                    geist(14., 400),
                    Block {
                        align: Some(align),
                        ..Block::default()
                    },
                )
            };
            scene(
                "text_align",
                "text",
                (420., 200.),
                PAPER,
                vec![
                    rect(10., 8., 190., 40., wash, 0.),
                    rect(220., 8., 190., 40., wash, 0.),
                    rect(10., 58., 190., 40., wash, 0.),
                    rect(220., 58., 190., 40., wash, 0.),
                    aligned(10., 8., TextAlign::Left),
                    aligned(220., 8., TextAlign::Center),
                    aligned(10., 58., TextAlign::Right),
                    aligned(220., 58., TextAlign::End),
                    rect(10., 108., 190., 80., wash, 0.),
                    rect(220., 108., 190., 80., wash, 0.),
                    set(
                        10.,
                        108.,
                        190.,
                        para,
                        geist(14., 400),
                        Block {
                            align: Some(TextAlign::Center),
                            rtl: true,
                            ..Block::default()
                        },
                    ),
                    set(
                        220.,
                        108.,
                        190.,
                        "שורות הפסקה הקצרה הזאת מיושרות לפי הבקשה.",
                        system(14., 400),
                        Block {
                            align: Some(TextAlign::Left),
                            ..rtl
                        },
                    ),
                ],
            )
        },
        {
            // Each case in Geist (left) and the system font (right): a
            // capital of two letters (`ß`), words after punctuation, a
            // hyphen, an apostrophe and a digit, and in the system font a
            // word's last sigma (Chrome draws Greek in Geist from Times, as
            // `text_scripts_mixed` notes). Each ends with a stop: Chrome
            // capitalizes an absolute block's first word only after a
            // block ending in one, its text read on from the last.
            const CASED: &str = "it's a foo-bar (test) of 3rd stra\u{df}e \u{e9}t\u{e9}.";
            const GREEK: &str =
                "it's a foo-bar (test) of 3rd stra\u{df}e \u{39f}\u{394}\u{39f}\u{3a3}.";
            let rows = [
                TextTransform::Uppercase,
                TextTransform::Lowercase,
                TextTransform::Capitalize,
            ];
            let mut items = Vec::new();
            for (k, transform) in rows.into_iter().enumerate() {
                let block = Block {
                    transform: Some(transform),
                    ..Block::default()
                };
                let y = 8. + 46. * k as f32;
                items.push(set(10., y, 200., CASED, geist(13., 400), block));
                items.push(set(220., y, 200., GREEK, system(13., 400), block));
            }
            scene("text_transform", "text", (430., 146.), PAPER, items)
        },
        scene(
            "text_justify",
            "text",
            (420., 120.),
            PAPER,
            vec![
                set(
                    10.,
                    8.,
                    190.,
                    PARAGRAPH,
                    geist(13., 400),
                    Block {
                        align: Some(TextAlign::Justify),
                        ..Block::default()
                    },
                ),
                set(
                    220.,
                    8.,
                    190.,
                    PARAGRAPH,
                    system(13., 400),
                    Block {
                        align: Some(TextAlign::Justify),
                        ..Block::default()
                    },
                ),
            ],
        ),
        {
            let pre = Block {
                pre: true,
                ..Block::default()
            };
            scene(
                "text_tabs",
                "text",
                (420., 110.),
                PAPER,
                vec![
                    set(10., 8., 400., "Name\tSize\tKind", geist(13., 400), pre),
                    set(10., 28., 400., "a\tbb\tccc", geist(13., 400), pre),
                    set(
                        10.,
                        48.,
                        400.,
                        "Longer name\t12 KB\tFile",
                        geist(13., 400),
                        pre,
                    ),
                    set(10., 74., 400., "\tIndented\tby tabs", system(13., 400), pre),
                ],
            )
        },
        scene(
            "text_wrap_narrow",
            "text",
            (420., 260.),
            PAPER,
            vec![
                plain(10., 8., 60., PARAGRAPH, geist(12., 400)),
                plain(90., 8., 100., PARAGRAPH, geist(12., 400)),
                plain(210., 8., 140., PARAGRAPH, system(12., 400)),
            ],
        ),
        // CSS breaks no word by default: a word wider than its box runs out
        // of it. zgx breaks it unless asked to keep it whole.
        {
            let whole = Block {
                keep_words: true,
                ..Block::default()
            };
            scene(
                "text_long_words",
                "text",
                (420., 120.),
                PAPER,
                vec![
                    set(
                        10.,
                        8.,
                        120.,
                        "Pneumonoultramicroscopicsilicovolcanoconiosis is long",
                        geist(13., 400),
                        whole,
                    ),
                    set(
                        10.,
                        60.,
                        120.,
                        "See https://example.com/a/very/long/path/without/any/spaces now",
                        system(13., 400),
                        whole,
                    ),
                ],
            )
        },
        scene(
            "text_on_colors",
            "text",
            (420., 150.),
            PAPER,
            vec![
                rect(10., 8., 195., 30., BLUE, 6.),
                plain(
                    20.,
                    14.,
                    180.,
                    "White on blue 14",
                    geist(14., 500).color(PAPER),
                ),
                rect(215., 8., 195., 30., yellow, 6.),
                plain(225., 14., 180., "Ink on yellow 14", geist(14., 500)),
                rect(10., 46., 195., 30., red, 6.),
                plain(
                    20.,
                    52.,
                    180.,
                    "White on red 13",
                    system(13., 400).color(PAPER),
                ),
                rect(215., 46., 195., 30., green, 6.),
                plain(225., 52., 180., "Ink on green 13", system(13., 400)),
                rect(10., 84., 400., 56., NIGHT, 8.),
                plain(
                    20.,
                    90.,
                    380.,
                    "Small 11 on night: judge my vow",
                    geist(11., 400).color(Color(229, 231, 235, 255)),
                ),
                plain(
                    20.,
                    110.,
                    380.,
                    "Yellow 16 on night",
                    system(16., 600).color(yellow),
                ),
            ],
        ),
        scene(
            "text_translucent",
            "text",
            (420., 150.),
            PAPER,
            vec![
                plain(
                    10.,
                    8.,
                    400.,
                    PANGRAM,
                    geist(15., 400).color(Color(24, 24, 27, 128)),
                ),
                plain(
                    10.,
                    32.,
                    400.,
                    PANGRAM,
                    system(15., 500).color(Color(37, 99, 235, 77)),
                ),
                set(
                    10.,
                    56.,
                    400.,
                    PANGRAM,
                    geist(15., 400),
                    Block {
                        opacity: Some(0.5),
                        ..Block::default()
                    },
                ),
                rect(10., 84., 400., 56., NIGHT, 8.),
                plain(
                    20.,
                    90.,
                    380.,
                    PANGRAM,
                    geist(15., 400).color(Color(255, 255, 255, 160)),
                ),
                plain(
                    20.,
                    114.,
                    380.,
                    "Translucent yellow 15",
                    system(15., 600).color(Color(250, 204, 21, 140)),
                ),
            ],
        ),
        {
            const SPACED: &str = "  Two  spaces,\ta tab,   three spaces\nand a line break.  ";
            const RAGGED: &str = "Words    with   runs     of spaces    between them, and\n  a new line  after   them.";
            let kept = |white_space, wrap, name| Block {
                white_space: Some((white_space, wrap, name)),
                ..Block::default()
            };
            let normal = kept(WhiteSpace::Collapse, true, "normal");
            let nowrap = kept(WhiteSpace::Collapse, false, "nowrap");
            let pre_line = kept(WhiteSpace::PreserveBreaks, true, "pre-line");
            let breaks = kept(WhiteSpace::BreakSpaces, true, "break-spaces");
            scene(
                "text_white_space",
                "text",
                (420., 230.),
                PAPER,
                vec![
                    set(10., 8., 400., SPACED, geist(13., 400), normal),
                    set(10., 30., 130., RAGGED, geist(13., 400), normal),
                    set(
                        150.,
                        30.,
                        260.,
                        "  On one\tline,   however\nlong.  ",
                        system(13., 400),
                        nowrap,
                    ),
                    set(150., 56., 260., SPACED, geist(13., 400), pre_line),
                    set(10., 150., 180., RAGGED, geist(13., 400), pre_line),
                    set(
                        200.,
                        110.,
                        90.,
                        "aaaa     bbbb      cccc  dd",
                        geist(13., 400),
                        breaks,
                    ),
                    set(300., 110., 110., RAGGED, system(13., 400), breaks),
                ],
            )
        },
        {
            let one = Block {
                clamp: Some(1),
                ..Block::default()
            };
            let three = Block {
                clamp: Some(3),
                ..Block::default()
            };
            scene(
                "text_line_clamp",
                "text",
                (420., 200.),
                PAPER,
                vec![
                    set(
                        10.,
                        8.,
                        180.,
                        "Quarterly report for the design team, final",
                        geist(13., 400),
                        one,
                    ),
                    set(
                        10.,
                        28.,
                        140.,
                        "Sphinx of black quartz, judge my vow",
                        system(13., 400),
                        one,
                    ),
                    set(210., 8., 200., "Short", geist(13., 400), one),
                    set(10., 60., 260., PARAGRAPH, geist(13., 400), three),
                    set(280., 60., 130., PARAGRAPH, system(12., 400), three),
                ],
            )
        },
        {
            let soft = Block {
                shadow: Some((1., 1., 2., Color(0, 0, 0, 128))),
                ..Block::default()
            };
            let glow = Block {
                shadow: Some((0., 0., 8., Color(59, 130, 246, 255))),
                ..Block::default()
            };
            let hard = Block {
                shadow: Some((2., 2., 0., Color(239, 68, 68, 255))),
                ..Block::default()
            };
            scene(
                "text_shadow",
                "text",
                (420., 130.),
                PAPER,
                vec![
                    set(
                        10.,
                        8.,
                        400.,
                        "Soft shadow under body text",
                        geist(15., 400),
                        soft,
                    ),
                    set(10., 40., 400., "Glow on a heading", geist(24., 700), glow),
                    set(10., 84., 400., "Hard offset shadow", system(18., 600), hard),
                ],
            )
        },
    ]
}
