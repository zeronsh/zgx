//! Text decoration scenes: underlines and strike-throughs in each line
//! style, thickness, colour and offset, zgx's rich text spans against CSS's
//! `text-decoration`. Each row is a sentence whose middle words carry the
//! decoration, their descenders showing where Chrome's underline skips the
//! ink (`text-decoration-skip-ink: auto`, its default) and zgx's doesn't.
use super::*;
use zgx::rich_text::{Decoration, LineStyle};

/// Which line a decoration draws.
#[derive(Clone, Copy)]
enum Kind {
    Underline,
    Strike,
}

/// A decoration as both draw it: its line, its style, how thick, its
/// colour (`None`: the text's) and an underline's offset (`None`: CSS's
/// `auto`).
#[derive(Clone, Copy)]
struct Deco {
    kind: Kind,
    line: LineStyle,
    thickness: f32,
    color: Option<Color>,
    offset: Option<f32>,
}

const fn deco(kind: Kind, line: LineStyle, thickness: f32) -> Deco {
    Deco {
        kind,
        line,
        thickness,
        color: None,
        offset: None,
    }
}

/// The decorated words: descenders for an underline to cross.
const WORDS: &str = "jumpy typography";

/// Row `i` of a scene: "Before {WORDS} after", the words decorated as `d`
/// says, in 16 px Geist on a 24 px line.
fn row(i: usize, d: Deco) -> (View, String) {
    let y = 10. + 30. * i as f32;
    let mut decoration = Decoration::new(d.thickness).line(d.line);
    if let Some(color) = d.color {
        decoration = decoration.color(color);
    }
    if let Some(offset) = d.offset {
        decoration = decoration.offset(offset);
    }
    let words = match d.kind {
        Kind::Underline => text_span(WORDS).underline(decoration),
        Kind::Strike => text_span(WORDS).strikethrough(decoration),
    };
    let view = View::from(
        rich_text()
            .child(text_span("Before "))
            .child(words)
            .child(text_span(" after")),
    )
    .absolute()
    .left(10.)
    .top(y)
    .font_family("Geist")
    .text_size(16.)
    .line_height(24.)
    .text_color(INK);
    let kind = match d.kind {
        Kind::Underline => "underline",
        Kind::Strike => "line-through",
    };
    let style = match d.line {
        LineStyle::Double => "double",
        LineStyle::Dotted => "dotted",
        LineStyle::Dashed => "dashed",
        LineStyle::Wavy => "wavy",
        _ => "solid",
    };
    let color = d.color.map_or_else(|| "currentcolor".to_string(), css);
    let offset = d
        .offset
        .map_or_else(|| "auto".to_string(), |px| format!("{px}px"));
    // As text_breadth's: on Linux the system's face before the generic one.
    let family = if cfg!(target_os = "linux") {
        "'Geist',system-ui,sans-serif"
    } else {
        "'Geist',sans-serif"
    };
    let html = format!(
        "<div style=\"position:absolute;left:10px;top:{y}px;white-space:nowrap;font:400 16px/24px {family};color:{}\">Before <span style=\"text-decoration:{kind} {style} {color};text-decoration-thickness:{}px;text-underline-offset:{offset}\">{WORDS}</span> after</div>",
        css(INK),
        d.thickness
    );
    (view, html)
}

fn rows(decos: &[Deco]) -> Vec<(View, String)> {
    decos.iter().enumerate().map(|(i, &d)| row(i, d)).collect()
}

fn height(rows: usize) -> f32 {
    20. + 30. * rows as f32
}

pub(super) fn scenes() -> Vec<Scene> {
    use Kind::{Strike, Underline};
    let red = Color(220, 38, 38, 255);
    let blue = Color(37, 99, 235, 255);
    let green = Color(22, 163, 74, 255);
    let orange = Color(234, 88, 12, 255);
    let underlines = [
        deco(Underline, LineStyle::Solid, 1.),
        deco(Underline, LineStyle::Double, 1.),
        deco(Underline, LineStyle::Dotted, 1.),
        deco(Underline, LineStyle::Dashed, 1.),
        Deco {
            color: Some(red),
            ..deco(Underline, LineStyle::Wavy, 1.)
        },
    ];
    let strikes = [
        deco(Strike, LineStyle::Solid, 1.),
        Deco {
            color: Some(red),
            ..deco(Strike, LineStyle::Solid, 2.)
        },
        deco(Strike, LineStyle::Double, 1.),
        deco(Strike, LineStyle::Dashed, 1.),
    ];
    let custom = [
        Deco {
            color: Some(blue),
            offset: Some(4.),
            ..deco(Underline, LineStyle::Solid, 2.)
        },
        Deco {
            offset: Some(2.),
            ..deco(Underline, LineStyle::Solid, 3.)
        },
        Deco {
            color: Some(green),
            offset: Some(1.),
            ..deco(Underline, LineStyle::Solid, 1.)
        },
        Deco {
            color: Some(orange),
            ..deco(Underline, LineStyle::Wavy, 2.)
        },
    ];
    vec![
        scene(
            "text_decorations_underline",
            "text",
            (330., height(underlines.len())),
            PAPER,
            rows(&underlines),
        ),
        scene(
            "text_decorations_strike",
            "text",
            (330., height(strikes.len())),
            PAPER,
            rows(&strikes),
        ),
        scene(
            "text_decorations_custom",
            "text",
            (330., height(custom.len())),
            PAPER,
            rows(&custom),
        ),
    ]
}
