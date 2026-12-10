//! What a view means drawn the same on the web as natively: SVG views,
//! gradients' angles, borders over the content, the controls' own looks, a
//! theme scope's text, absolute children of a box laid out as its child,
//! and empty text (scripts/parity/run.py `--dom` compares the pictures).

use std::sync::Arc;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;
use zgx::{
    canvas::GradientStop,
    compose::{
        button, checkbox, column, div, progress, slider, svg, text, text_input, theme_scope,
    },
    reactive::Runtime,
    scene::Color,
    style::Styled,
    svg::SvgData,
    theme::ThemeOverride,
};

fn host() -> web_sys::Element {
    super::new_host(false)
}

/// The mounted view's own element (inside the root that carries the
/// theme's typography).
fn first(host: &web_sys::Element) -> web_sys::Element {
    host.first_element_child()
        .unwrap()
        .first_element_child()
        .unwrap()
}

fn computed(element: &web_sys::Element, property: &str) -> String {
    web_sys::window()
        .unwrap()
        .get_computed_style(element)
        .unwrap()
        .unwrap()
        .get_property_value(property)
        .unwrap()
}

fn rect(element: &web_sys::Element) -> (f64, f64, f64, f64) {
    let r = element.get_bounding_client_rect();
    (r.left(), r.top(), r.width(), r.height())
}

const RED: Color = Color(255, 0, 0, 255);
const DOT: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 2 2\"><circle cx=\"1\" cy=\"1\" r=\"1\"/></svg>";

#[wasm_bindgen_test]
fn an_svg_view_shows_its_picture() {
    let runtime = Runtime::new();
    let host = host();
    let data = SvgData::new(DOT.as_bytes().to_vec()).unwrap();
    let tinted = data.tinted(RED);
    let _mounted = zgx_dom::mount(
        &runtime,
        &host,
        column()
            .child(svg("Dot", Arc::new(data)).w(16.).h(16.))
            .child(svg("Red dot", Arc::new(tinted)).w(16.).h(16.)),
    );
    let view = first(&host);
    let (plain, red) = (
        view.children().item(0).unwrap(),
        view.children().item(1).unwrap(),
    );
    // Not the unsupported placeholder: an image, heard by its label.
    assert_eq!(plain.get_attribute("role").as_deref(), Some("img"));
    assert_eq!(plain.get_attribute("aria-label").as_deref(), Some("Dot"));
    // As drawn, fitted to the box.
    let picture = plain.first_element_child().unwrap();
    assert!(computed(&picture, "background-image").contains("data:image/svg+xml"));
    assert_eq!(rect(&picture).2, 16.);
    // Tinted: its shape a mask over the tint.
    let picture = red.first_element_child().unwrap();
    assert!(computed(&picture, "mask-image").contains("data:image/svg+xml"));
    assert_eq!(computed(&picture, "background-color"), "rgb(255, 0, 0)");
}

#[wasm_bindgen_test]
fn a_gradient_runs_at_its_angle() {
    let runtime = Runtime::new();
    let host = host();
    let stops = vec![
        GradientStop {
            offset: 0.,
            color: RED,
        },
        GradientStop {
            offset: 1.,
            color: Color(0, 0, 255, 255),
        },
    ];
    // zgx's angle 0 runs left to right: CSS's 90deg.
    let _mounted = zgx_dom::mount(
        &runtime,
        &host,
        column().w(40.).h(10.).bg_gradient(0., stops),
    );
    let image = computed(&first(&host), "background-image");
    assert!(image.starts_with("linear-gradient(90deg"), "{image}");
}

#[wasm_bindgen_test]
fn a_border_over_the_content_takes_no_room() {
    let runtime = Runtime::new();
    let host = host();
    let _mounted = zgx_dom::mount(
        &runtime,
        &host,
        column()
            .w(40.)
            .h(20.)
            .border(2.)
            .border_color(RED)
            .border_over(true)
            .rounded(4.)
            .child(div().w(10.).h(10.)),
    );
    let view = first(&host);
    let inner = view.first_element_child().unwrap();
    // The content starts at the box's edge: the border is drawn over it.
    assert_eq!(rect(&inner).0, rect(&view).0);
    assert_eq!(computed(&view, "border-top-width"), "0px");
    assert_eq!(computed(&view, "outline-width"), "2px");
    assert_eq!(computed(&view, "outline-offset"), "-2px");
    assert_eq!(computed(&view, "outline-color"), "rgb(255, 0, 0)");
}

#[wasm_bindgen_test]
fn controls_look_as_zgx_draws_them() {
    let runtime = Runtime::new();
    let host = host();
    let value = runtime.signal(String::from("text"));
    let _mounted = zgx_dom::mount(
        &runtime,
        &host,
        column()
            .child(button().child(text("Save")))
            .child(text_input("Name", value)),
    );
    let view = first(&host);
    let (save, field) = (
        view.children().item(0).unwrap(),
        view.children().item(1).unwrap(),
    );
    // A button's fill, padding and corners.
    assert_eq!(computed(&save, "padding-top"), "8px");
    assert_eq!(computed(&save, "padding-left"), "12px");
    assert_ne!(computed(&save, "background-color"), "rgba(0, 0, 0, 0)");
    // From their shared class: no style of each one's own to follow the
    // theme.
    assert_eq!(save.get_attribute("style"), None);
    assert_eq!(field.get_attribute("style"), None);
    assert_ne!(computed(&save, "border-top-left-radius"), "0px");
    // A field's outline, over its content.
    assert_eq!(computed(&field, "outline-width"), "1px");
    assert_eq!(computed(&field, "outline-offset"), "-1px");
    assert_eq!(computed(&field, "border-top-width"), "0px");
    // Focused, zgx's ring: its outline in the focus colour, not the
    // browser's own.
    let resting = computed(&save, "outline-style");
    save.unchecked_ref::<web_sys::HtmlElement>()
        .focus()
        .unwrap();
    if save.matches(":focus-visible").unwrap() {
        assert_eq!(computed(&save, "outline-style"), "solid");
        assert_eq!(computed(&save, "outline-width"), "1px");
        assert_ne!(resting, "solid");
    }
}

#[wasm_bindgen_test]
fn a_checkbox_draws_zgx_s_box() {
    let runtime = Runtime::new();
    let on = runtime.signal(false);
    let host = host();
    let _mounted = zgx_dom::mount(&runtime, &host, checkbox("Wrap", on.clone()));
    let label = first(&host);
    let children = label.children();
    let input = children.item(0).unwrap();
    let indicator = children.item(1).unwrap();
    // The browser's box is there for the keys and assistive technology,
    // unseen; zgx's box shows.
    assert_eq!(input.get_attribute("type").as_deref(), Some("checkbox"));
    assert_eq!(computed(&input, "opacity"), "0");
    assert_eq!(rect(&indicator).2, 16.);
    let off = computed(&indicator, "background-color");
    input.unchecked_ref::<web_sys::HtmlElement>().click();
    zgx_dom::flush();
    assert!(on.get());
    assert_ne!(computed(&indicator, "background-color"), off);
    assert_eq!(label.text_content().unwrap(), "Wrap");
    // Laid out as zgx's: a row, padded.
    assert_eq!(computed(&label, "flex-direction"), "row");
    assert_eq!(computed(&label, "padding-left"), "4px");
}

#[wasm_bindgen_test]
fn a_slider_and_a_progress_bar_draw_as_zgx_s() {
    let runtime = Runtime::new();
    let value = runtime.signal(30_f32);
    let done = runtime.signal(0.5_f32);
    let host = host();
    let _mounted = zgx_dom::mount(
        &runtime,
        &host,
        column()
            .child(slider("Volume", value.clone(), 0.0..=100.))
            .child(progress("Done", done)),
    );
    let view = first(&host);
    let (range, bar) = (
        view.children().item(0).unwrap(),
        view.children().item(1).unwrap(),
    );
    // zgx's rail and fill, in the theme's colours, filled to the value.
    assert_eq!(computed(&range, "appearance"), "none");
    assert_eq!(computed(&range, "--zv").trim(), "0.3");
    assert!(!computed(&range, "--zgx-accent").trim().is_empty());
    assert!(!computed(&range, "--zgx-hover").trim().is_empty());
    value.set(50.);
    zgx_dom::flush();
    assert_eq!(computed(&range, "--zv").trim(), "0.5");
    assert_eq!(computed(&range, "width"), "240px");
    assert_eq!(computed(&range, "padding-left"), "8px");
    // A bar as zgx's: its well, filled in the text's colour.
    assert_eq!(computed(&bar, "appearance"), "none");
    assert_eq!(computed(&bar, "width"), "240px");
    assert_eq!(computed(&bar, "height"), "8px");
}

#[wasm_bindgen_test]
fn a_theme_scope_s_text_takes_its_theme_s_colour() {
    let runtime = Runtime::new();
    let host = host();
    let _mounted = zgx_dom::mount(
        &runtime,
        &host,
        column()
            .child(theme_scope(
                ThemeOverride::new().theme(zgx::theme::LIGHT),
                text("light").id("light"),
            ))
            .child(theme_scope(
                ThemeOverride::new().theme(zgx::theme::DARK),
                text("dark").id("dark"),
            )),
    );
    let document = web_sys::window().unwrap().document().unwrap();
    let red = |id: &str| -> u32 {
        let element = document
            .query_selector(&format!("[data-id={id}]"))
            .unwrap()
            .unwrap();
        let color = computed(&element, "color");
        color
            .trim_start_matches("rgb(")
            .trim_start_matches("rgba(")
            .split(',')
            .next()
            .unwrap()
            .trim()
            .parse()
            .unwrap()
    };
    // Dark text on the light theme, light on the dark.
    assert!(red("light") < 128, "light theme's text");
    assert!(red("dark") > 128, "dark theme's text");
}

#[wasm_bindgen_test]
fn absolute_children_of_a_theme_scope_place_against_its_parent() {
    let runtime = Runtime::new();
    let host = host();
    let _mounted = zgx_dom::mount(
        &runtime,
        &host,
        column().ml(30.).w(100.).h(100.).child(theme_scope(
            ThemeOverride::new().theme(zgx::theme::LIGHT),
            div().absolute().left(10.).top(10.).w(5.).h(5.).id("dot"),
        )),
    );
    let view = first(&host);
    let dot = web_sys::window()
        .unwrap()
        .document()
        .unwrap()
        .query_selector("[data-id=dot]")
        .unwrap()
        .unwrap();
    let (x, y, ..) = rect(&view);
    let (dx, dy, ..) = rect(&dot);
    assert_eq!((dx - x, dy - y), (10., 10.));
}

#[wasm_bindgen_test]
fn empty_text_takes_a_line() {
    let runtime = Runtime::new();
    let host = host();
    let _mounted = zgx_dom::mount(
        &runtime,
        &host,
        column()
            .child(column().child(text("")))
            .child(column().child(text("x"))),
    );
    let view = first(&host);
    let empty = rect(&view.children().item(0).unwrap()).3;
    let line = rect(&view.children().item(1).unwrap()).3;
    assert!(line > 0.);
    assert_eq!(empty, line);
}

#[wasm_bindgen_test]
fn a_select_shows_and_types_ahead_on_the_web() {
    use zgx_components::SelectOption;
    let runtime = Runtime::new();
    let value = runtime.signal(String::from("m"));
    let host = host();
    let _mounted = zgx_dom::mount(
        &runtime,
        &host,
        zgx_components::select(
            "Size",
            value.clone(),
            vec![
                SelectOption::new("s", "Small"),
                SelectOption::new("m", "Medium"),
                SelectOption::new("l", "Large"),
            ],
            "",
        ),
    );
    let trigger = host.query_selector("button").unwrap().unwrap();
    assert!(trigger.text_content().unwrap().contains("Medium"));
    // Typing chooses, closed, timed on the browser's clock.
    let init = web_sys::KeyboardEventInit::new();
    init.set_key("l");
    init.set_bubbles(true);
    init.set_cancelable(true);
    let event =
        web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init).unwrap();
    trigger.dispatch_event(&event).unwrap();
    zgx_dom::flush();
    assert_eq!(value.get(), "l");
}

#[wasm_bindgen_test]
fn a_control_s_look_follows_its_theme_scope() {
    let runtime = Runtime::new();
    let dark = runtime.signal(false);
    let host = host();
    let followed = dark.clone();
    let _mounted = zgx_dom::mount(
        &runtime,
        &host,
        zgx::compose::theme_scope_with(
            move || {
                ThemeOverride::new().theme(if followed.get() {
                    zgx::theme::DARK
                } else {
                    zgx::theme::LIGHT
                })
            },
            button().id("save").child(text("Save")),
        ),
    );
    let save = host.query_selector("[data-id=save]").unwrap().unwrap();
    let light = computed(&save, "background-color");
    dark.set(true);
    zgx_dom::flush();
    assert_ne!(computed(&save, "background-color"), light);
}
