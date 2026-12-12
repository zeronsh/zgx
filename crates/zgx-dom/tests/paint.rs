//! What a box paints, as the browser draws it: gradients (linear at zgx's
//! angle, radial and conic brushes, `bg_radial`, text and mask gradients)
//! and `svg` views.

use std::sync::Arc;
use wasm_bindgen_test::*;
use zgx::{
    affine::Affine,
    canvas::{Brush, GradientStop},
    compose::{column, svg, text},
    decoration::Gradient,
    reactive::Runtime,
    scene::Color,
    style::Styled,
    svg::SvgData,
};

const RED: Color = Color(255, 0, 0, 255);
const BLUE: Color = Color(0, 0, 255, 255);

fn stops() -> Vec<GradientStop> {
    vec![
        GradientStop {
            offset: 0.,
            color: RED,
        },
        GradientStop {
            offset: 1.,
            color: BLUE,
        },
    ]
}

/// `view` mounted on a host of its own, and its element's computed style
/// `property`.
fn computed(view: zgx::compose::View, property: &str) -> String {
    let runtime = Runtime::new();
    let host = super::new_host(false);
    let mounted = zgx_dom::mount(&runtime, &host, view);
    let element = host
        .first_element_child()
        .unwrap()
        .first_element_child()
        .unwrap();
    let value = style_of(&element, property);
    std::mem::forget((runtime, mounted));
    value
}

fn style_of(element: &web_sys::Element, property: &str) -> String {
    web_sys::window()
        .unwrap()
        .get_computed_style(element)
        .unwrap()
        .unwrap()
        .get_property_value(property)
        .unwrap()
}

#[wasm_bindgen_test]
fn a_linear_gradient_runs_along_zgxs_angle() {
    // zgx's 0 runs left to right: CSS's 90deg.
    let image = computed(
        column().w(40.).h(20.).bg_gradient(0., stops()),
        "background-image",
    );
    assert!(image.starts_with("linear-gradient(90deg"), "{image}");
    // Down: CSS's 180deg, its default, which it leaves out.
    let image = computed(
        column()
            .w(40.)
            .h(20.)
            .bg_gradient(std::f32::consts::FRAC_PI_2, stops()),
        "background-image",
    );
    assert!(
        image.starts_with("linear-gradient(rgb(255, 0, 0)"),
        "{image}"
    );
}

#[wasm_bindgen_test]
fn radial_and_conic_brushes_are_css_gradients() {
    let ellipse = Brush::radial(
        Affine::scale(30., 20.).then(Affine::translation(40., 25.)),
        stops(),
    )
    .unwrap();
    let image = computed(column().w(80.).h(50.).bg_fill(ellipse), "background-image");
    assert!(
        image.starts_with("radial-gradient(30px 20px at 40px 25px"),
        "{image}"
    );
    // Its first colour along +x turned 45° clockwise: CSS's from 135deg.
    let cone = Brush::conic(
        Affine::rotation(std::f32::consts::FRAC_PI_4).then(Affine::translation(40., 25.)),
        stops(),
    )
    .unwrap();
    let image = computed(column().w(80.).h(50.).bg_fill(cone), "background-image");
    assert!(
        image.starts_with("conic-gradient(from 135deg at 40px 25px"),
        "{image}"
    );
}

#[wasm_bindgen_test]
fn bg_radial_reads_back_from_its_shader() {
    let [a, b] = [stops()[0], stops()[1]];
    let image = computed(
        column().w(80.).h(50.).bg_radial((0.25, 0.5), 1., [a, b]),
        "background-image",
    );
    assert!(image.starts_with("radial-gradient(at 25% 50%"), "{image}");
    assert!(image.contains("rgb(255, 0, 0) 0%"), "{image}");
    assert!(image.contains("rgb(0, 0, 255) 100%"), "{image}");
}

#[wasm_bindgen_test]
fn text_and_mask_gradients_clip_to_glyphs_and_alpha() {
    let linear = Gradient::Linear {
        angle: 0.,
        stops: stops().into(),
    };
    let runtime = Runtime::new();
    let host = super::new_host(false);
    let _mounted = zgx_dom::mount(
        &runtime,
        &host,
        column()
            .child(text("Gradient").text_gradient(linear.clone()))
            .child(column().w(40.).h(20.).mask_gradient(linear)),
    );
    let view = host
        .first_element_child()
        .unwrap()
        .first_element_child()
        .unwrap();
    let words = view.children().item(0).unwrap();
    assert_eq!(style_of(&words, "background-clip"), "text");
    assert!(style_of(&words, "background-image").starts_with("linear-gradient(90deg"));
    assert_eq!(
        style_of(&words, "-webkit-text-fill-color"),
        "rgba(0, 0, 0, 0)"
    );
    let masked = view.children().item(1).unwrap();
    assert!(style_of(&masked, "mask-image").starts_with("linear-gradient(90deg"));
}

#[wasm_bindgen_test]
fn svg_views_draw_their_source() {
    let source = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 2 2"><rect width="2" height="2" fill="red"/></svg>"#;
    let data = Arc::new(SvgData::new(source.as_bytes().to_vec()).unwrap());
    let runtime = Runtime::new();
    let host = super::new_host(false);
    let _mounted = zgx_dom::mount(
        &runtime,
        &host,
        column()
            .child(svg("square", data.clone()).w(30.).h(20.))
            .child(svg("tinted", Arc::new(data.tinted(BLUE))).w(30.).h(20.)),
    );
    let view = host
        .first_element_child()
        .unwrap()
        .first_element_child()
        .unwrap();
    let plain = view.children().item(0).unwrap();
    assert_eq!(plain.get_attribute("aria-label").as_deref(), Some("square"));
    assert!(plain.get_attribute("data-unsupported").is_none());
    let art = plain.first_element_child().unwrap();
    assert!(
        style_of(&art, "background-image").contains("data:image/svg+xml"),
        "the artwork is the source"
    );
    assert_eq!(style_of(&art, "width"), "30px");
    assert_eq!(style_of(&art, "height"), "20px");
    // Tinted: its tint through the artwork's alpha.
    let art = view
        .children()
        .item(1)
        .unwrap()
        .first_element_child()
        .unwrap();
    assert_eq!(style_of(&art, "background-color"), "rgb(0, 0, 255)");
    assert!(style_of(&art, "mask-image").contains("data:image/svg+xml"));
}

#[wasm_bindgen_test]
fn images_are_drawn_from_a_property_set_once() {
    // Red then blue, two pixels wide.
    let image =
        Arc::new(zgx::image::ImageData::new(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 255]).unwrap());
    let layer = zgx::decoration::LayerStyle {
        paint: zgx::decoration::LayerPaint::Image(image.clone()),
        css: Default::default(),
    };
    let runtime = Runtime::new();
    let host = super::new_host(false);
    let _mounted = zgx_dom::mount(
        &runtime,
        &host,
        column()
            .child(
                column()
                    .w(40.)
                    .h(20.)
                    .bg(Color(0, 128, 0, 255))
                    .bg_image(image.clone(), zgx::style::ObjectFit::Cover),
            )
            .child(column().w(40.).h(20.).bg_layers(vec![layer])),
    );
    let view = host
        .first_element_child()
        .unwrap()
        .first_element_child()
        .unwrap();
    let property = zgx::compose::__dom::css_image_property(image.id());
    let root = web_sys::window()
        .unwrap()
        .document()
        .unwrap()
        .document_element()
        .unwrap();
    assert!(
        style_of(&root, &property).starts_with("url(\"data:image/png"),
        "the page holds the image's pixels once"
    );
    let fitted = view.children().item(0).unwrap();
    assert!(style_of(&fitted, "background-image").starts_with("url(\"data:image/png"));
    assert_eq!(style_of(&fitted, "background-size"), "cover");
    // Under the image: its `bg`.
    assert_eq!(style_of(&fitted, "background-color"), "rgb(0, 128, 0)");
    let layered = view.children().item(1).unwrap();
    assert!(style_of(&layered, "background-image").starts_with("url(\"data:image/png"));
}

#[wasm_bindgen_test]
fn current_color_icons_take_the_text_colour() {
    let source = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 2 2"><rect width="1" height="2" fill="currentColor"/><rect x="1" width="1" height="2" fill="red"/></svg>"#;
    let data = SvgData::new(source.as_bytes().to_vec()).unwrap();
    let view = column()
        .text_color(BLUE)
        .child(svg("icon", Arc::new(data.current_color())).w(20.).h(20.));
    let runtime = Runtime::new();
    let host = super::new_host(false);
    let _mounted = zgx_dom::mount(&runtime, &host, view);
    let icon = host
        .first_element_child()
        .unwrap()
        .first_element_child()
        .unwrap()
        .first_element_child()
        .unwrap();
    let art = icon.first_element_child().unwrap();
    let image = style_of(&art, "background-image");
    // Drawn as given, its `currentColor` the colour here: no mask.
    assert!(image.contains("rgb(0%2C%200%2C%20255)"), "{image}");
    assert!(
        !image.to_ascii_lowercase().contains("currentcolor"),
        "{image}"
    );
    assert_eq!(style_of(&art, "mask-image"), "none");
}
