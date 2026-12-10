//! A wrapping row breaks on the unrounded text widths, as Chrome does: 55.43 + 4 + 179.38
//! is 238.81, which does not fit 238.
use std::sync::Arc;
use zgx::layout::{FlexWrap, Length};
use zgx::scene::*;
use zgx::text_layout::{FontStyle, LetterSpacing};
use zgx_gpu::GpuRenderer;
#[test]
fn a_wrap_row_breaks_on_the_unrounded_sum_of_its_texts() {
    let gpu = GpuRenderer::new(600, 200).unwrap();
    let mut scene = Scene::new(600., 200.);
    gpu.install_text(&mut scene);
    let row = scene.append(
        scene.root(),
        NodeKind::Container(Layout::Row),
        Style {
            width: Some(238.),
            layout_options: Some(Arc::new(zgx::layout::LayoutOptions {
                wrap: Some(FlexWrap::Wrap),
                gap_x: Some(Length::Px(4.)),
                ..Default::default()
            })),
            ..Style::default()
        },
    );
    let mut add = |text: &str, size: f32, font: FontStyle| {
        let id = scene.append(
            row,
            NodeKind::Text {
                text: text.into(),
                color: Color(0, 0, 0, 255),
                font_size: size,
            },
            Style::default(),
        );
        scene.set_font(id, font);
        id
    };
    let a = add(
        "$100",
        24.,
        FontStyle {
            weight: 600,
            letter_spacing: LetterSpacing::px(-0.6),
            ..Default::default()
        },
    );
    let b = add(
        "/ month / seat, billed monthly",
        13.,
        FontStyle {
            weight: 500,
            ..Default::default()
        },
    );
    scene.flush();
    assert_eq!(scene.bounds(a).y, 0.);
    assert!(
        scene.bounds(b).y > 0.,
        "the suffix wraps under the price: {:?}",
        scene.bounds(b)
    );
}

/// A row's texts shrink from their max-content widths (CSS's flex base
/// size), in proportion to them, as Chrome lays them out: measured in
/// headless Chrome 157, 16px system-ui, `display:flex` rows of `<span>`s.
#[test]
fn a_row_shrinks_its_texts_from_their_whole_widths() {
    use zgx::{compose::prelude::*, scene::Rect, widgets::Ui};
    let mut ui = Ui::new(400., 400.);
    let services = zgx_gpu::TextServices::new();
    services.install(&mut ui.scene.borrow_mut());
    let t = |s: &str, id: &str| text(s).text_size(16.).id(id);
    // Two texts in a row `w` wide, `p0` and `p1`.
    let pair = |w: f32, p: &str, second: &str, style: fn(View) -> View| {
        row()
            .w(w)
            .text_wrap(true)
            .child(style(t("Hello wide words", &format!("{p}0"))))
            .child(style(t(second, &format!("{p}1"))))
    };
    let view = ui.mount(
        column()
            .w(400.)
            .items_start()
            // `overflow:hidden; text-overflow:ellipsis; white-space:nowrap`
            .child(pair(50., "a", "Hi", |v| v.truncate()))
            // Wrapping, at its longest word at the least (`min-width:auto`).
            .child(pair(50., "b", "Hi", |v| v))
            // Wrapping, with `min-width:0`.
            .child(pair(50., "c", "Hi", |v| v.min_w(0.)))
            .child(pair(120., "e", "Hi there", |v| v))
            .child(pair(120., "f", "Hi there", |v| v.truncate())),
    );
    ui.prepare_frame();
    let scene = ui.scene.borrow();
    let at = |id: &str| -> Rect { scene.layout_bounds(view.find(id).unwrap()) };
    let near = |id: &str, width: f32, height: f32| {
        let r = at(id);
        assert!(
            (r.width - width).abs() < 0.02 && (r.height - height).abs() < 0.01,
            "{id}: {r:?}, Chrome's {width} x {height}"
        );
    };
    near("a0", 44.52, 18.);
    near("a1", 5.48, 18.);
    near("b0", 44.03, 54.);
    near("b1", 15.2, 54.);
    near("c0", 44.52, 54.);
    near("c1", 5.48, 54.);
    near("e0", 82., 36.);
    near("e1", 38., 36.);
    near("f0", 82., 18.);
    near("f1", 38., 18.);
}
