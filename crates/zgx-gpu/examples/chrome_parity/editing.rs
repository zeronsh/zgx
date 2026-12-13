//! More editing scenes: a field's caret inside a word and in right-to-left
//! text, a selection over a paragraph of mixed sizes, colours, an emoji and
//! a right-to-left word, and fields and buttons in their states (focused
//! with a ring, disabled). Hover and press take a pointer, which Chrome's
//! capture has none of: they are not here.
use super::*;
use zgx::scene::Direction;

const BLUE: Color = Color(37, 99, 235, 255);
/// A focus ring's colour: the accent at 40%.
const RING: Color = Color(37, 99, 235, 102);
/// A selection's wash in both.
const WASH: Color = Color(191, 219, 254, 255);

/// A field at (`x`, `y`), 220 by 36, holding `value` in 16 px Geist,
/// styled alike in both: focused, its border blue and a 2 px ring outside
/// it; disabled, at half opacity.
fn state_field(x: f32, y: f32, value: &'static str, disabled: bool) -> (View, String) {
    let view = component(move |cx| text_input("Name", cx.state(value.to_string())))
        .absolute()
        .left(x)
        .top(y)
        .w(220.)
        .h(36.)
        .px(8.)
        .bg(PAPER)
        .border(1.)
        .border_color(GREY)
        .rounded(4.)
        .focus(|s| s.border_color(BLUE).outline(2., RING).outline_offset(1.))
        .font_family("Geist")
        .text_size(16.)
        .text_color(INK)
        .disabled(disabled)
        .disabled_style(|s| s.opacity(0.5));
    let html = format!(
        "<div style=\"position:absolute;left:{x}px;top:{y}px;width:220px;height:36px\"><input value=\"{value}\"{} style=\"box-sizing:border-box;width:100%;height:100%;margin:0;padding:0 8px;background:#fff;border:1px solid {};border-radius:4px;outline:none;font:400 16px Geist;color:{}\"></div>",
        if disabled { " disabled" } else { "" },
        css(GREY),
        css(INK)
    );
    (view, html)
}

/// A button at (`x`, `y`), 120 by 32, its label centred, styled alike:
/// focused, a 2 px ring 2 px outside it; disabled, at half opacity.
fn state_button(x: f32, y: f32, label: &'static str, disabled: bool) -> (View, String) {
    let view = button()
        .absolute()
        .left(x)
        .top(y)
        .w(120.)
        .h(32.)
        .bg(BLUE)
        .rounded(6.)
        .items_center()
        .justify_center()
        .focus(|s| s.outline(2., BLUE).outline_offset(2.))
        .disabled(disabled)
        .disabled_style(|s| s.opacity(0.5))
        .child(
            text(label)
                .font_family("Geist")
                .text_size(14.)
                .font_weight(500)
                .text_color(PAPER),
        );
    let html = format!(
        "<div style=\"position:absolute;left:{x}px;top:{y}px;width:120px;height:32px\"><button{} style=\"box-sizing:border-box;width:100%;height:100%;margin:0;padding:0;border:0;border-radius:6px;background:{};color:{};font:500 14px Geist\">{label}</button></div>",
        if disabled { " disabled" } else { "" },
        css(BLUE),
        css(PAPER)
    );
    (view, html)
}

/// The views' first, focused.
fn focus_first(ui: &mut Ui, handle: &zgx::compose::ViewHandle) {
    let first = handle.find("0").expect("the first view");
    ui.input.focus(&ui.scene, Some(first));
}

/// Focus styles: in Chrome, `:focus` (a script's focus shows it, as zgx's).
const FOCUS_CSS: &str = "<style>input:focus{border-color:rgb(37,99,235)!important;outline:2px solid rgba(37,99,235,0.4)!important;outline-offset:1px}input:disabled,button:disabled{opacity:0.5}button:focus{outline:2px solid rgb(37,99,235);outline-offset:2px}</style>";

/// A paragraph of mixed sizes and colours, an emoji and a right-to-left
/// word, selectable, its selection washed alike in both (square, as
/// Chrome's).
fn mixed_paragraph() -> (View, String) {
    let view = View::from(
        rich_text()
            .selectable(true)
            .selection_color(WASH)
            .selection_radius(0.)
            .child(text_span("Small "))
            .child(text_span("large ").text_size(22.))
            .child(text_span("blue ").text_color(BLUE))
            .child(text_span("🎉 "))
            .child(text_span("שלום"))
            .child(text_span(" and more")),
    )
    .absolute()
    .left(10.)
    .top(10.)
    .w(300.)
    .font_family("Geist")
    .text_size(14.)
    .line_height(28.)
    .text_color(INK);
    let html = format!(
        "<style>.mixed::selection,.mixed *::selection{{background:{}}}</style><div class=mixed style=\"position:absolute;left:10px;top:10px;width:300px;font:400 14px/28px Geist,sans-serif;color:{}\">Small <span style=\"font-size:22px\">large </span><span style=\"color:{}\">blue </span>🎉 שלום and more</div>",
        css(WASH),
        css(INK),
        css(BLUE)
    );
    (view, html)
}

pub(super) fn scenes() -> Vec<Scene> {
    // Each script runs at 1.9 s of the 2 s Chrome runs (`run.py`'s virtual
    // time): a caret, blinking every half second from the focus, shows as
    // it is captured, as zgx's (which doesn't blink here) does.
    vec![
        // Its caret inside a word: "Reta|ined".
        scene(
            "field_caret_middle",
            "editing",
            (240., 56.),
            PAPER,
            vec![field()],
        )
        .after_mount(
            |ui, handle| focus_field(ui, handle, 4),
            "setTimeout(() => { const f = document.querySelector('input'); f.focus(); f.setSelectionRange(4, 4); }, 1900);",
        ),
        // A right-to-left field, its caret after three letters (six bytes
        // in zgx, three UTF-16 units in Chrome).
        scene(
            "field_caret_rtl",
            "editing",
            (240., 56.),
            PAPER,
            vec![{
                let (view, html) =
                    field_with("שלום עולם", |editor| editor.direction(Direction::Rtl), "");
                (view, html.replace("<input ", "<input dir=\"rtl\" "))
            }],
        )
        .after_mount(
            |ui, handle| focus_field(ui, handle, 6),
            "setTimeout(() => { const f = document.querySelector('input'); f.focus(); f.setSelectionRange(3, 3); }, 1900);",
        ),
        // The same paragraph unselected: its line is CSS's line box, as
        // tall as its 22 px word's half-leading box reaches above the 14 px
        // text's (31 px of a 28 px line height at 1x).
        scene(
            "text_mixed_sizes",
            "text",
            (320., 72.),
            PAPER,
            vec![mixed_paragraph()],
        ),
        // A selection over a paragraph of mixed text, all of it.
        scene(
            "selection_mixed",
            "editing",
            (320., 72.),
            PAPER,
            vec![mixed_paragraph()],
        )
        .after_mount(
            |ui, handle| {
                let paragraph = handle.find("0").expect("the paragraph");
                ui.select_all_text(paragraph);
            },
            "setTimeout(() => { getSelection().selectAllChildren(document.querySelector('.mixed')); }, 1900);",
        ),
        // A focused field with its ring, above a disabled one.
        scene(
            "controls_field_states",
            "controls",
            (240., 102.),
            PAPER,
            vec![state_field(10., 10., "Focused", false), {
                let (view, html) = state_field(10., 56., "Disabled", true);
                (view, format!("{FOCUS_CSS}{html}"))
            }],
        )
        .after_mount(
            // The caret placed, at the start: a script's focus leaves
            // Chrome's where the field's selection was (0 for one never
            // selected in), zgx's editor at its text's end.
            |ui, handle| focus_field(ui, handle, 0),
            "setTimeout(() => { const f = document.querySelector('input'); f.focus(); f.setSelectionRange(0, 0); }, 1900);",
        ),
        // A focused button with its ring beside a disabled one.
        scene(
            "controls_button_states",
            "controls",
            (280., 52.),
            PAPER,
            vec![state_button(10., 10., "Focused", false), {
                let (view, html) = state_button(150., 10., "Disabled", true);
                (view, format!("{FOCUS_CSS}{html}"))
            }],
        )
        .after_mount(focus_first, "setTimeout(() => { document.querySelector('button').focus(); }, 1900);"),
    ]
}
