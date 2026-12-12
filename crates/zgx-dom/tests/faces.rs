//! A text's faces and language as the browser takes them: its family, the
//! families it falls back to (`font_fallbacks`), each inherited on its own as
//! in zgx, then sans-serif, as zgx falls back to sans faces, never to the
//! browser's standard serif; and its language (`lang`).

use wasm_bindgen_test::*;
use zgx::{
    compose::{column, text},
    reactive::Runtime,
    style::Styled,
    text_layout::FontFamily,
};

/// `element`'s computed `font-family`, its names without quotes or spaces.
fn families(element: &web_sys::Element) -> String {
    web_sys::window()
        .unwrap()
        .get_computed_style(element)
        .unwrap()
        .unwrap()
        .get_property_value("font-family")
        .unwrap()
        .chars()
        .filter(|c| !matches!(c, '"' | '\'' | ' '))
        .collect()
}

fn semitic() -> Vec<FontFamily> {
    vec!["Arial Hebrew".into(), "Geeza Pro".into()]
}

#[wasm_bindgen_test]
fn fallback_families_follow_the_family_each_inherited_on_its_own() {
    let runtime = Runtime::new();
    let host = super::new_host(false);
    let _mounted = zgx_dom::mount(
        &runtime,
        &host,
        column()
            .font_family("Geist")
            .font_fallbacks(semitic())
            .child(text("שלום").id("both"))
            .child(text("שלום").font_family("Inter").id("family"))
            .child(
                column()
                    .font_fallbacks(vec![FontFamily::Monospace])
                    .child(text("שלום").id("fallbacks")),
            )
            .child(text("שלום").font_fallbacks(Vec::new()).id("none")),
    );
    let find = |id: &str| host.query_selector(&format!("[id={id}]")).unwrap().unwrap();
    assert_eq!(
        families(&find("both")),
        "Geist,ArialHebrew,GeezaPro,sans-serif"
    );
    assert_eq!(
        families(&find("family")),
        "Inter,ArialHebrew,GeezaPro,sans-serif",
        "its own family, its parent's fallbacks"
    );
    assert_eq!(
        families(&find("fallbacks")),
        "Geist,ui-monospace,SFMono-Regular,Menlo,Consolas,monospace,sans-serif",
        "its parent's family, its own fallbacks"
    );
    assert_eq!(
        families(&find("none")),
        "Geist,sans-serif",
        "no fallbacks of its own"
    );
}

#[wasm_bindgen_test]
fn a_language_reaches_lang_and_what_it_holds() {
    let runtime = Runtime::new();
    let host = super::new_host(false);
    let _mounted = zgx_dom::mount(
        &runtime,
        &host,
        column()
            .lang("ja")
            .child(text("直").id("inside"))
            .child(text("直").lang("zh-Hans").id("own")),
    );
    let find = |id: &str| host.query_selector(&format!("[id={id}]")).unwrap().unwrap();
    assert_eq!(
        find("own").get_attribute("lang").as_deref(),
        Some("zh-Hans")
    );
    assert!(find("inside").matches(":lang(ja)").unwrap());
    assert!(find("own").matches(":lang(zh-Hans)").unwrap());
}
